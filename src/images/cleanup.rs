//! Removes what no application or service needs any more: tags nobody runs, builds no tag
//! points to, scans of old builds and their SBOM files.

use std::collections::HashSet;
use std::path::Path;

use sqlx::SqlitePool;

use crate::Result;
use crate::images::scan::{SBOM_DIR, sbom_file_name};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct CleanupSummary {
    pub tags: u64,
    pub builds: u64,
    pub scans: u64,
    pub sboms: usize,
}

/// Prune the database, then the SBOM files in `images_dir/sboms`.
pub async fn run(pool: &SqlitePool, images_dir: &Path) -> Result<CleanupSummary> {
    let mut summary = prune(pool).await?;
    summary.sboms = remove_sboms(pool, &images_dir.join(SBOM_DIR)).await?;
    Ok(summary)
}

async fn prune(pool: &SqlitePool) -> Result<CleanupSummary> {
    let mut summary = CleanupSummary::default();
    // deleting a tag frees its build, and deleting a build frees its base tag and base build
    loop {
        let tags = sqlx::query(
            r#"
            DELETE FROM image_tag
            WHERE NOT EXISTS (SELECT 1 FROM application_image a
                              WHERE a.image_id = image_tag.image_id AND a.tag = image_tag.tag)
              AND NOT EXISTS (SELECT 1 FROM service_image s
                              WHERE s.image_id = image_tag.image_id AND s.tag = image_tag.tag)
              AND NOT EXISTS (SELECT 1 FROM image_build b WHERE b.base_tag_id = image_tag.id)
            "#,
        )
        .execute(pool)
        .await?
        .rows_affected();
        let builds = sqlx::query(
            r#"
            DELETE FROM image_build
            WHERE NOT EXISTS (SELECT 1 FROM image_tag t WHERE t.current_build_id = image_build.id)
              AND NOT EXISTS (SELECT 1 FROM image_build b WHERE b.base_build_id = image_build.id)
            "#,
        )
        .execute(pool)
        .await?
        .rows_affected();
        summary.tags += tags;
        summary.builds += builds;
        if tags == 0 && builds == 0 {
            break;
        }
    }
    // an old base build stays for the base status, but its scan is of no use
    sqlx::query(
        r#"
        DELETE FROM image_vulnerability
        WHERE NOT EXISTS (SELECT 1 FROM image_tag t WHERE t.current_build_id = image_vulnerability.build_id)
        "#,
    )
    .execute(pool)
    .await?;
    summary.scans = sqlx::query(
        r#"
        DELETE FROM image_scan
        WHERE NOT EXISTS (SELECT 1 FROM image_tag t WHERE t.current_build_id = image_scan.build_id)
        "#,
    )
    .execute(pool)
    .await?
    .rows_affected();
    Ok(summary)
}

/// Remove the SBOM files of builds no tag points to (only current builds are scanned).
async fn remove_sboms(pool: &SqlitePool, dir: &Path) -> Result<usize> {
    let kept: HashSet<String> = sqlx::query_scalar::<_, String>(
        r#"
        SELECT b.digest FROM image_build b
        WHERE EXISTS (SELECT 1 FROM image_tag t WHERE t.current_build_id = b.id)
        "#,
    )
    .fetch_all(pool)
    .await?
    .iter()
    .map(|digest| sbom_file_name(digest))
    .collect();
    let mut entries = match tokio::fs::read_dir(dir).await {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(e) => return Err(e.into()),
    };
    let mut removed = 0;
    while let Some(entry) = entries.next_entry().await? {
        let stale = entry.file_type().await?.is_file()
            && !kept.contains(entry.file_name().to_string_lossy().as_ref());
        if stale {
            tokio::fs::remove_file(entry.path()).await?;
            removed += 1;
        }
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::images::test_pool;

    async fn exec(pool: &SqlitePool, sql: &'static str) {
        sqlx::query(sql).execute(pool).await.expect(sql);
    }

    async fn ids(pool: &SqlitePool, sql: &'static str) -> Vec<String> {
        sqlx::query_scalar::<_, String>(sql)
            .fetch_all(pool)
            .await
            .expect(sql)
    }

    /// `app:1` runs on build b-app1, whose base `base:1` moved from b-old to b-new.
    /// `app:0` is no longer linked; its build b-app0 had base build b-gone.
    async fn seed(pool: &SqlitePool) {
        exec(
            pool,
            r#"
            INSERT INTO application (id, name, environment, status) VALUES ('a1', 'App', 'prd', 'active');
            INSERT INTO image (id, name) VALUES ('i-app', 'ghcr.io/x/app'), ('i-base', 'docker.io/library/base');
            INSERT INTO image_tag (id, image_id, tag) VALUES
                ('t-app1', 'i-app', '1'), ('t-app0', 'i-app', '0'),
                ('t-base1', 'i-base', '1'), ('t-base0', 'i-base', '0');
            INSERT INTO image_build (id, image_id, digest) VALUES
                ('b-new', 'i-base', 'sha256:new'), ('b-old', 'i-base', 'sha256:old'),
                ('b-gone', 'i-base', 'sha256:gone');
            INSERT INTO image_build (id, image_id, digest, base_tag_id, base_build_id) VALUES
                ('b-app1', 'i-app', 'sha256:app1', 't-base1', 'b-old'),
                ('b-app0', 'i-app', 'sha256:app0', 't-base0', 'b-gone');
            UPDATE image_tag SET current_build_id = 'b-app1' WHERE id = 't-app1';
            UPDATE image_tag SET current_build_id = 'b-app0' WHERE id = 't-app0';
            UPDATE image_tag SET current_build_id = 'b-new' WHERE id = 't-base1';
            UPDATE image_tag SET current_build_id = 'b-gone' WHERE id = 't-base0';
            INSERT INTO application_image (application_id, image_id, tag) VALUES ('a1', 'i-app', '1');
            INSERT INTO image_scan (build_id) VALUES ('b-app1'), ('b-old'), ('b-app0');
            INSERT INTO image_vulnerability (build_id, vuln_id, packages, pkg_type, installed, fixed, severity, category) VALUES
                ('b-app1', 'CVE-1', 'p', 'deb', '1', '2', 'High', 'system'),
                ('b-old', 'CVE-1', 'p', 'deb', '1', '2', 'High', 'system');
            "#,
        )
        .await;
    }

    #[tokio::test]
    async fn prunes_unused_tags_builds_and_old_scans() {
        let pool = test_pool().await;
        seed(&pool).await;

        let summary = prune(&pool).await.unwrap();

        assert_eq!(
            ids(&pool, "SELECT id FROM image_tag ORDER BY id").await,
            ["t-app1", "t-base1"]
        );
        assert_eq!(
            ids(&pool, "SELECT id FROM image_build ORDER BY id").await,
            ["b-app1", "b-new", "b-old"]
        );
        assert_eq!(
            ids(&pool, "SELECT build_id FROM image_scan").await,
            ["b-app1"]
        );
        assert_eq!(
            ids(&pool, "SELECT build_id FROM image_vulnerability").await,
            ["b-app1"]
        );
        assert_eq!(summary.tags, 2);
        assert_eq!(summary.builds, 2);
        assert_eq!(summary.scans, 1);

        assert_eq!(prune(&pool).await.unwrap(), CleanupSummary::default());
    }

    #[tokio::test]
    async fn removes_the_sboms_of_builds_no_tag_points_to() {
        let pool = test_pool().await;
        let dir = std::env::temp_dir().join(format!("auto-cleanup-{}", std::process::id()));
        let sboms = dir.join(SBOM_DIR);
        tokio::fs::create_dir_all(sboms.join("not-a-file"))
            .await
            .unwrap();
        // no scan row: an SBOM stays even when its first Grype run failed
        let keep = sboms.join(sbom_file_name("sha256:b"));
        let stale = sboms.join(sbom_file_name("sha256:old"));
        tokio::fs::write(&keep, "{}").await.unwrap();
        tokio::fs::write(&stale, "{}").await.unwrap();
        exec(
            &pool,
            "INSERT INTO image (id, name) VALUES ('i', 'x'); \
             INSERT INTO image_build (id, image_id, digest) VALUES ('b', 'i', 'sha256:b'); \
             INSERT INTO image_tag (id, image_id, tag, current_build_id) VALUES ('t', 'i', '1', 'b'); \
             INSERT INTO application (id, name, environment, status) VALUES ('a', 'A', 'prd', 'active'); \
             INSERT INTO application_image (application_id, image_id, tag) VALUES ('a', 'i', '1');",
        )
        .await;

        let summary = run(&pool, &dir).await.unwrap();

        assert_eq!(summary.sboms, 1);
        assert!(keep.exists());
        assert!(!stale.exists());
        tokio::fs::remove_dir_all(&dir).await.unwrap();
    }
}
