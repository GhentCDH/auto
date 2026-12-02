//! Moves the old free-text image references of applications and services to image links.
//!
//! Migration `20261201120100` copied the values to `image_ref_backfill` and dropped the
//! columns. This runs at every start and does nothing once the table is empty.

use serde::Deserialize;
use sqlx::SqlitePool;
use tracing::{info, warn};

use crate::images::refs::{self, ImageRef};
use crate::models::CreateNote;
use crate::service;
use crate::{Error, Result};

#[derive(sqlx::FromRow)]
struct BackfillRow {
    rowid: i64,
    owner_type: String,
    owner_id: String,
    value: String,
}

#[derive(Deserialize)]
struct LegacyRef {
    url: String,
    #[serde(default)]
    alias: Option<String>,
}

pub async fn run(pool: &SqlitePool) -> Result<()> {
    let rows = sqlx::query_as::<_, BackfillRow>(
        "SELECT rowid, owner_type, owner_id, value FROM image_ref_backfill",
    )
    .fetch_all(pool)
    .await?;
    if !rows.is_empty() {
        info!("moving {} old image references to image links", rows.len());
    }
    // one row at a time: each one writes several tables
    for row in rows {
        move_row(pool, &row).await?;
        sqlx::query("DELETE FROM image_ref_backfill WHERE rowid = ?1")
            .bind(row.rowid)
            .execute(pool)
            .await?;
    }
    Ok(())
}

async fn move_row(pool: &SqlitePool, row: &BackfillRow) -> Result<()> {
    let Ok(legacy) = serde_json::from_str::<Vec<LegacyRef>>(&row.value) else {
        return keep_as_note(pool, row, &[row.value.as_str()]).await;
    };
    let mut lost: Vec<&str> = Vec::new();
    for item in &legacy {
        let linked = match refs::from_legacy(&item.url, item.alias.as_deref()) {
            Some(image_ref) => link(pool, row, &image_ref).await?,
            None => false,
        };
        if !linked {
            lost.push(item.url.as_str());
        }
    }
    if lost.is_empty() {
        return Ok(());
    }
    keep_as_note(pool, row, &lost).await
}

/// False when the link failed and the value should be kept in a note. An owner that is
/// gone needs neither.
async fn link(pool: &SqlitePool, row: &BackfillRow, image_ref: &ImageRef) -> Result<bool> {
    let image = service::image::get_or_create_by_name(pool, &image_ref.name).await?;
    let tag = image_ref.tag.as_deref();
    let linked = match row.owner_type.as_str() {
        "application" => {
            service::image::link_application(pool, &row.owner_id, &image.id, tag, None).await
        }
        _ => service::image::link_service(pool, &row.owner_id, &image.id, tag, None).await,
    };
    match linked {
        Ok(()) => Ok(true),
        Err(Error::NotFound(e)) => {
            warn!("image refs backfill: {}: {e}", row.owner_id);
            Ok(true)
        }
        Err(e) => {
            warn!(
                "image refs backfill: cannot link {} to {}: {e}",
                image.name, row.owner_id
            );
            Ok(false)
        }
    }
}

async fn keep_as_note(pool: &SqlitePool, row: &BackfillRow, values: &[&str]) -> Result<()> {
    let list: Vec<String> = values.iter().map(|v| format!("- `{v}`")).collect();
    let note = CreateNote {
        entity_type: row.owner_type.clone(),
        entity_id: row.owner_id.clone(),
        title: "Old image references".to_string(),
        content: Some(format!(
            "These image references could not be read when image links replaced the \
             old field. Link the right image by hand:\n\n{}",
            list.join("\n")
        )),
        note_type: Some("general".to_string()),
        url: None,
        is_pinned: false,
    };
    service::note::create(pool, note).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::images::test_pool;

    #[tokio::test]
    async fn moves_refs_to_links_and_keeps_the_rest_as_a_note() {
        let pool = test_pool().await;
        sqlx::query("INSERT INTO application (id, name) VALUES ('app-1', 'Dbbe')")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO image_ref_backfill (owner_type, owner_id, value) VALUES ('application', 'app-1', ?1)",
        )
        .bind(r#"[{"url":"ghcr.io","alias":"ghentcdh/dbbe"},{"url":"not a reference"}]"#)
        .execute(&pool)
        .await
        .unwrap();

        run(&pool).await.unwrap();

        let links = service::image::for_application(&pool, "app-1")
            .await
            .unwrap();
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].name, "ghcr.io/ghentcdh/dbbe");
        assert_eq!(links[0].tag, "latest");
        let (notes,) = sqlx::query_as::<_, (i64,)>(
            "SELECT COUNT(*) FROM note WHERE entity_type = 'application' AND entity_id = 'app-1'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(notes, 1);
        let (left,) = sqlx::query_as::<_, (i64,)>("SELECT COUNT(*) FROM image_ref_backfill")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(left, 0);

        // a second start does nothing
        run(&pool).await.unwrap();
        assert_eq!(
            service::image::for_application(&pool, "app-1")
                .await
                .unwrap()
                .len(),
            1
        );
    }
}
