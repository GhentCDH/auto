use sqlx::SqlitePool;

use crate::images::MAX_BASE_DEPTH;
use crate::images::refs;
use crate::images::scan::ScanSummary;
use crate::models::{
    BaseStep, BaseStepRow, BuildDetail, BuildRef, CreateImage, FollowedTag, Image, ImageDependent,
    ImageRelation, ImageUsage, ImageUser, ImageVulnerability, ImageWithRelations,
    PaginatedResponse, PaginationParams, TagDetail, UpdateImage, UsageRow, VulnerabilityHit,
    new_id,
};
use crate::{Error, Result};

// sqlx 0.9 only takes static SQL strings (a `format!` string needs `AssertSqlSafe`), so every
// query spells out its columns.

pub async fn list(
    pool: &SqlitePool,
    params: &PaginationParams,
) -> Result<PaginatedResponse<Image>> {
    let search_pattern = params.search.as_ref().map(|s| format!("%{s}%"));
    let images = sqlx::query_as::<_, Image>(
        r#"
        SELECT id, name, description, source_repo, workflow, created_at, updated_at, created_by
        FROM image
        WHERE (?1 IS NULL OR name LIKE ?1 OR description LIKE ?1 OR source_repo LIKE ?1)
        ORDER BY name COLLATE NOCASE ASC
        LIMIT ?2 OFFSET ?3
        "#,
    )
    .bind(&search_pattern)
    .bind(params.limit() as i32)
    .bind(params.offset() as i32)
    .fetch_all(pool)
    .await?;

    let (total,) = sqlx::query_as::<_, (i64,)>(
        r#"
        SELECT COUNT(*) FROM image
        WHERE (?1 IS NULL OR name LIKE ?1 OR description LIKE ?1 OR source_repo LIKE ?1)
        "#,
    )
    .bind(&search_pattern)
    .fetch_one(pool)
    .await?;

    Ok(PaginatedResponse::new(images, total, params))
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<Image> {
    sqlx::query_as::<_, Image>(
        r#"
        SELECT id, name, description, source_repo, workflow, created_at, updated_at, created_by
        FROM image WHERE id = ?1
        "#,
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| Error::NotFound(format!("Image with id '{id}' not found")))
}

/// The image with this normalized name, if Auto knows it.
pub async fn find_by_name(pool: &SqlitePool, name: &str) -> Result<Option<Image>> {
    Ok(sqlx::query_as::<_, Image>(
        r#"
        SELECT id, name, description, source_repo, workflow, created_at, updated_at, created_by
        FROM image WHERE name = ?1
        "#,
    )
    .bind(name)
    .fetch_optional(pool)
    .await?)
}

/// The image with this (already normalized) name, created when missing.
pub async fn get_or_create_by_name(pool: &SqlitePool, name: &str) -> Result<Image> {
    sqlx::query("INSERT INTO image (id, name) VALUES (?1, ?2) ON CONFLICT (name) DO NOTHING")
        .bind(new_id())
        .bind(name)
        .execute(pool)
        .await?;
    find_by_name(pool, name)
        .await?
        .ok_or_else(|| Error::NotFound(format!("Image '{name}' not found")))
}

pub async fn get_with_relations(pool: &SqlitePool, id: &str) -> Result<ImageWithRelations> {
    let image = get(pool, id).await?;
    let tags = tag_details(pool, id).await?;
    let applications = applications_of(pool, id).await?;
    let services = services_of(pool, id).await?;
    let dependents = dependents_of(pool, id).await?;
    let rebuild_command = image
        .workflow
        .as_deref()
        .and_then(crate::images::rebuild_command);
    Ok(ImageWithRelations {
        image,
        tags,
        applications,
        services,
        dependents,
        rebuild_command,
    })
}

async fn dependents_of(pool: &SqlitePool, image_id: &str) -> Result<Vec<ImageDependent>> {
    Ok(sqlx::query_as::<_, ImageDependent>(
        r#"
        SELECT di.id AS image_id, di.name AS image_name, dt.id AS tag_id, dt.tag,
               bt.id AS base_tag_id, bt.tag AS base_tag,
               v.base_status AS status, v.behind_since
        FROM image_tag bt
        JOIN image_build b ON b.base_tag_id = bt.id
        JOIN image_build_base v ON v.build_id = b.id
        JOIN image_tag dt ON dt.current_build_id = b.id
        JOIN image di ON di.id = dt.image_id
        WHERE bt.image_id = ?1
        ORDER BY di.name COLLATE NOCASE, dt.tag
        "#,
    )
    .bind(image_id)
    .fetch_all(pool)
    .await?)
}

async fn vulnerabilities(pool: &SqlitePool, build_id: &str) -> Result<Vec<ImageVulnerability>> {
    Ok(sqlx::query_as::<_, ImageVulnerability>(
        r#"
        SELECT vuln_id, packages, pkg_type, installed, fixed, severity, risk, kev, epss, url,
               category
        FROM image_vulnerability
        WHERE build_id = ?1
        ORDER BY risk DESC, vuln_id
        "#,
    )
    .bind(build_id)
    .fetch_all(pool)
    .await?)
}

pub async fn build_detail(pool: &SqlitePool, build_id: &str) -> Result<BuildDetail> {
    let mut detail = sqlx::query_as::<_, BuildDetail>(
        r#"
        SELECT b.id, b.digest, b.platform_digest, b.created, b.revision, b.has_provenance,
               b.first_seen, v.base, v.base_status, v.behind_since,
               COALESCE(s.runtimes, '[]') AS runtimes, s.scanned_at, s.error AS scan_error,
               COALESCE(s.not_fixable, 0) AS not_fixable
        FROM image_build b
        JOIN image_build_base v ON v.build_id = b.id
        LEFT JOIN image_scan s ON s.build_id = b.id
        WHERE b.id = ?1
        "#,
    )
    .bind(build_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| Error::NotFound(format!("Image build with id '{build_id}' not found")))?;
    detail.vulnerabilities = vulnerabilities(pool, build_id).await?;
    detail.lineage = lineage(pool, build_id).await?;
    Ok(detail)
}

/// The base of a build, the base of that base build, and so on.
async fn lineage(pool: &SqlitePool, build_id: &str) -> Result<Vec<BaseStep>> {
    let mut steps = Vec::new();
    let mut next = Some(build_id.to_string());
    while let Some(id) = next.take().filter(|_| steps.len() < MAX_BASE_DEPTH) {
        let Some(row) = sqlx::query_as::<_, BaseStepRow>(
            r#"
            SELECT bi.id AS image_id, bi.name AS image_name, bt.id AS tag_id, bt.tag,
                   ub.id AS used_id, ub.digest AS used_digest,
                   ub.platform_digest AS used_platform_digest, ub.created AS used_created,
                   cb.digest AS current_digest, cb.platform_digest AS current_platform_digest,
                   cb.created AS current_created, v.base_status AS status, v.behind_since
            FROM image_build b
            JOIN image_build_base v ON v.build_id = b.id
            JOIN image_tag bt ON bt.id = b.base_tag_id
            JOIN image bi ON bi.id = bt.image_id
            LEFT JOIN image_build ub ON ub.id = b.base_build_id
            LEFT JOIN image_build cb ON cb.id = bt.current_build_id
            WHERE b.id = ?1
            "#,
        )
        .bind(&id)
        .fetch_optional(pool)
        .await?
        else {
            break;
        };
        next = row.used_id;
        steps.push(BaseStep {
            image_id: row.image_id,
            image_name: row.image_name,
            tag_id: row.tag_id,
            tag: row.tag,
            used: row.used_digest.map(|digest| BuildRef {
                digest,
                platform_digest: row.used_platform_digest,
                created: row.used_created,
            }),
            current: row.current_digest.map(|digest| BuildRef {
                digest,
                platform_digest: row.current_platform_digest,
                created: row.current_created,
            }),
            status: row.status,
            behind_since: row.behind_since,
        });
    }
    Ok(steps)
}

async fn tag_details(pool: &SqlitePool, image_id: &str) -> Result<Vec<TagDetail>> {
    let tags = sqlx::query_as::<_, TagRow>(
        r#"
        SELECT id, tag, checked_at, error, current_build_id
        FROM image_tag
        WHERE image_id = ?1
        ORDER BY tag COLLATE NOCASE
        "#,
    )
    .bind(image_id)
    .fetch_all(pool)
    .await?;
    let mut details = Vec::with_capacity(tags.len());
    for tag in tags {
        let build = match &tag.current_build_id {
            Some(id) => Some(build_detail(pool, id).await?),
            None => None,
        };
        details.push(TagDetail {
            id: tag.id,
            tag: tag.tag,
            checked_at: tag.checked_at,
            error: tag.error,
            build,
        });
    }
    Ok(details)
}

#[derive(sqlx::FromRow)]
struct TagRow {
    id: String,
    tag: String,
    checked_at: Option<String>,
    error: Option<String>,
    current_build_id: Option<String>,
}

/// Every application/service image link, optionally for one application or service.
async fn usages(
    pool: &SqlitePool,
    application_id: Option<&str>,
    service_id: Option<&str>,
) -> Result<Vec<UsageRow>> {
    Ok(sqlx::query_as::<_, UsageRow>(
        r#"
        SELECT 'application' AS entity_type, a.id AS entity_id, a.name AS entity_name,
               a.environment, i.id AS image_id, i.name AS image_name, i.workflow, ai.tag,
               t.current_build_id AS build_id, t.error AS poll_error
        FROM application_image ai
        JOIN application a ON a.id = ai.application_id
        JOIN image i ON i.id = ai.image_id
        LEFT JOIN image_tag t ON t.image_id = i.id AND t.tag = ai.tag
        WHERE ?2 IS NULL AND (?1 IS NULL OR a.id = ?1)
        UNION ALL
        SELECT 'service', s.id, s.name, s.environment, i.id, i.name, i.workflow, si.tag,
               t.current_build_id, t.error
        FROM service_image si
        JOIN service s ON s.id = si.service_id
        JOIN image i ON i.id = si.image_id
        LEFT JOIN image_tag t ON t.image_id = i.id AND t.tag = si.tag
        WHERE ?1 IS NULL AND (?2 IS NULL OR s.id = ?2)
        ORDER BY entity_name COLLATE NOCASE, image_name
        "#,
    )
    .bind(application_id)
    .bind(service_id)
    .fetch_all(pool)
    .await?)
}

fn usage(row: UsageRow, build: Option<BuildDetail>) -> ImageUsage {
    let mut usage = ImageUsage {
        rebuild_command: row
            .workflow
            .as_deref()
            .and_then(crate::images::rebuild_command),
        entity_type: row.entity_type,
        entity_id: row.entity_id,
        entity_name: row.entity_name,
        environment: row.environment,
        image_id: row.image_id,
        image_name: row.image_name,
        tag: row.tag,
        poll_error: row.poll_error,
        base_status: "not polled".to_string(),
        digest: None,
        built: None,
        base: None,
        behind_since: None,
        runtimes: Vec::new(),
        scanned_at: None,
        scan_error: None,
        fixable: 0,
        fixable_system: 0,
        fixable_app: 0,
        kev: 0,
        critical: 0,
        max_risk: 0.0,
        not_fixable: 0,
    };
    let Some(build) = build else {
        return usage;
    };
    let vulns = &build.vulnerabilities;
    usage.fixable = vulns.len() as i64;
    usage.fixable_app = vulns.iter().filter(|v| v.category == "app").count() as i64;
    usage.fixable_system = usage.fixable - usage.fixable_app;
    usage.kev = vulns.iter().filter(|v| v.kev).count() as i64;
    usage.critical = vulns
        .iter()
        .filter(|v| v.severity.eq_ignore_ascii_case("critical"))
        .count() as i64;
    usage.max_risk = vulns.iter().map(|v| v.risk).fold(0.0, f64::max);
    usage.digest = Some(build.digest);
    usage.built = build.created;
    usage.base = build.base;
    usage.base_status = build.base_status;
    usage.behind_since = build.behind_since;
    usage.runtimes = build.runtimes;
    usage.scanned_at = build.scanned_at;
    usage.scan_error = build.scan_error;
    usage.not_fixable = build.not_fixable;
    usage
}

/// The overview: every application/service image, with the state of its build.
pub async fn overview(
    pool: &SqlitePool,
    application_id: Option<&str>,
    service_id: Option<&str>,
    fixable_only: bool,
    kev_only: bool,
) -> Result<Vec<ImageUsage>> {
    let rows = usages(pool, application_id, service_id).await?;
    let mut result = Vec::with_capacity(rows.len());
    for row in rows {
        let build = match &row.build_id {
            Some(id) => Some(build_detail(pool, id).await?),
            None => None,
        };
        let usage = usage(row, build);
        if (fixable_only && usage.fixable == 0) || (kev_only && usage.kev == 0) {
            continue;
        }
        result.push(usage);
    }
    Ok(result)
}

/// Per application/service: does its current build have this vulnerability (exact id,
/// case insensitive), or a fixable vulnerability in a package whose name contains `package`?
pub async fn lookup(
    pool: &SqlitePool,
    vuln_id: Option<&str>,
    package: Option<&str>,
) -> Result<Vec<VulnerabilityHit>> {
    if vuln_id.is_none() && package.is_none() {
        return Err(Error::ValidationError("give `id` or `package`".to_string()));
    }
    let id = vuln_id.map(str::to_ascii_lowercase);
    let package = package.map(str::to_ascii_lowercase);
    let rows = usages(pool, None, None).await?;
    let mut hits = Vec::with_capacity(rows.len());
    for row in rows {
        let build = match &row.build_id {
            Some(build_id) => Some(build_detail(pool, build_id).await?),
            None => None,
        };
        let scanned = build
            .as_ref()
            .is_some_and(|b| b.scanned_at.is_some() && b.scan_error.is_none());
        let matching: Vec<ImageVulnerability> = build
            .map(|b| b.vulnerabilities)
            .unwrap_or_default()
            .into_iter()
            .filter(|v| {
                id.as_deref()
                    .is_none_or(|id| v.vuln_id.to_ascii_lowercase() == id)
                    && package
                        .as_deref()
                        .is_none_or(|p| v.packages.to_ascii_lowercase().contains(p))
            })
            .collect();
        let status = match (matching.is_empty(), scanned) {
            (false, _) => "affected",
            (true, true) => "not affected",
            (true, false) => "not scanned",
        };
        hits.push(VulnerabilityHit {
            status: status.to_string(),
            vulnerabilities: matching,
            rebuild_command: row
                .workflow
                .as_deref()
                .and_then(crate::images::rebuild_command),
            entity_type: row.entity_type,
            entity_id: row.entity_id,
            entity_name: row.entity_name,
            environment: row.environment,
            image_id: row.image_id,
            image_name: row.image_name,
            tag: row.tag,
        });
    }
    Ok(hits)
}

/// The followed tag `tag` of an image, created when missing. Returns its id.
pub async fn ensure_tag(pool: &SqlitePool, image_id: &str, tag: &str) -> Result<String> {
    sqlx::query(
        r#"
        INSERT INTO image_tag (id, image_id, tag) VALUES (?1, ?2, ?3)
        ON CONFLICT (image_id, tag) DO NOTHING
        "#,
    )
    .bind(new_id())
    .bind(image_id)
    .bind(tag)
    .execute(pool)
    .await?;
    let (id,) =
        sqlx::query_as::<_, (String,)>("SELECT id FROM image_tag WHERE image_id = ?1 AND tag = ?2")
            .bind(image_id)
            .bind(tag)
            .fetch_one(pool)
            .await?;
    Ok(id)
}

/// A build to insert, with its base when known.
#[derive(Default)]
pub struct NewBuild<'a> {
    pub image_id: &'a str,
    pub digest: &'a str,
    pub platform_digest: Option<&'a str>,
    pub created: Option<&'a str>,
    pub revision: Option<&'a str>,
    pub has_provenance: bool,
    pub base: Option<NewBase<'a>>,
}

/// The base of a new build: its tag, the base build it was made on, and how many layers.
pub struct NewBase<'a> {
    pub tag_id: &'a str,
    pub build_id: &'a str,
    pub layers: i64,
}

pub async fn followed_tags(pool: &SqlitePool, image_id: Option<&str>) -> Result<Vec<FollowedTag>> {
    Ok(sqlx::query_as::<_, FollowedTag>(
        r#"
        SELECT t.id AS tag_id, i.id AS image_id, i.name AS image_name, t.tag
        FROM image_tag t
        JOIN image i ON i.id = t.image_id
        WHERE (?1 IS NULL OR i.id = ?1)
        ORDER BY i.name, t.tag
        "#,
    )
    .bind(image_id)
    .fetch_all(pool)
    .await?)
}

/// Followed tags that were never polled, e.g. base tags found during this poll.
pub async fn unpolled_tags(pool: &SqlitePool) -> Result<Vec<FollowedTag>> {
    Ok(sqlx::query_as::<_, FollowedTag>(
        r#"
        SELECT t.id AS tag_id, i.id AS image_id, i.name AS image_name, t.tag
        FROM image_tag t
        JOIN image i ON i.id = t.image_id
        WHERE t.checked_at IS NULL
        ORDER BY i.name, t.tag
        "#,
    )
    .fetch_all(pool)
    .await?)
}

/// The id of the build of an image with this digest, if Auto has it.
pub async fn build_by_digest(
    pool: &SqlitePool,
    image_id: &str,
    digest: &str,
) -> Result<Option<String>> {
    Ok(sqlx::query_scalar::<_, String>(
        "SELECT id FROM image_build WHERE image_id = ?1 AND digest = ?2",
    )
    .bind(image_id)
    .bind(digest)
    .fetch_optional(pool)
    .await?)
}

pub async fn insert_build(pool: &SqlitePool, build: &NewBuild<'_>) -> Result<String> {
    let id = new_id();
    sqlx::query(
        r#"
        INSERT INTO image_build (id, image_id, digest, platform_digest, created, revision,
                                 has_provenance, base_tag_id, base_build_id, base_layers)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
        "#,
    )
    .bind(&id)
    .bind(build.image_id)
    .bind(build.digest)
    .bind(build.platform_digest)
    .bind(build.created)
    .bind(build.revision)
    .bind(build.has_provenance)
    .bind(build.base.as_ref().map(|b| b.tag_id))
    .bind(build.base.as_ref().map(|b| b.build_id))
    .bind(build.base.as_ref().map(|b| b.layers))
    .execute(pool)
    .await?;
    Ok(id)
}

pub async fn set_tag_build(pool: &SqlitePool, tag_id: &str, build_id: &str) -> Result<()> {
    sqlx::query(
        r#"
        UPDATE image_tag SET current_build_id = ?2, checked_at = datetime('now'), error = NULL
        WHERE id = ?1
        "#,
    )
    .bind(tag_id)
    .bind(build_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn set_tag_error(pool: &SqlitePool, tag_id: &str, error: &str) -> Result<()> {
    sqlx::query("UPDATE image_tag SET checked_at = datetime('now'), error = ?2 WHERE id = ?1")
        .bind(tag_id)
        .bind(error)
        .execute(pool)
        .await?;
    Ok(())
}

/// Labels of the newest build win; a missing label keeps what is there.
pub async fn set_image_labels(
    pool: &SqlitePool,
    image_id: &str,
    source_repo: Option<&str>,
    workflow: Option<&str>,
) -> Result<()> {
    sqlx::query(
        r#"
        UPDATE image
        SET source_repo = COALESCE(?2, source_repo), workflow = COALESCE(?3, workflow),
            updated_at = datetime('now')
        WHERE id = ?1
        "#,
    )
    .bind(image_id)
    .bind(source_repo)
    .bind(workflow)
    .execute(pool)
    .await?;
    Ok(())
}

/// A build to scan: the current build of a followed tag.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ScanTarget {
    pub build_id: String,
    pub image_name: String,
    pub digest: String,
    pub base_layers: Option<i64>,
}

/// The current builds of every followed tag, or of one image's tags.
pub async fn scan_targets(pool: &SqlitePool, image_id: Option<&str>) -> Result<Vec<ScanTarget>> {
    Ok(sqlx::query_as::<_, ScanTarget>(
        r#"
        SELECT DISTINCT b.id AS build_id, i.name AS image_name, b.digest, b.base_layers
        FROM image_tag t
        JOIN image_build b ON b.id = t.current_build_id
        JOIN image i ON i.id = b.image_id
        WHERE (?1 IS NULL OR i.id = ?1)
        ORDER BY i.name
        "#,
    )
    .bind(image_id)
    .fetch_all(pool)
    .await?)
}

/// Replace the scan of a build: its fixable vulnerabilities and the summary row.
pub async fn save_scan(pool: &SqlitePool, build_id: &str, summary: &ScanSummary) -> Result<()> {
    let runtimes = serde_json::to_string(&summary.runtimes)
        .map_err(|e| Error::InternalError(format!("runtimes: {e}")))?;
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM image_vulnerability WHERE build_id = ?1")
        .bind(build_id)
        .execute(&mut *tx)
        .await?;
    for vuln in &summary.vulns {
        sqlx::query(
            r#"
            INSERT INTO image_vulnerability
                (build_id, vuln_id, packages, pkg_type, installed, fixed, severity, risk, kev, epss, category, url)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
            "#,
        )
        .bind(build_id)
        .bind(&vuln.vuln_id)
        .bind(vuln.packages.join(", "))
        .bind(&vuln.pkg_type)
        .bind(&vuln.installed)
        .bind(&vuln.fixed)
        .bind(&vuln.severity)
        .bind(vuln.risk)
        .bind(vuln.kev)
        .bind(vuln.epss)
        .bind(vuln.category.as_str())
        .bind(&vuln.url)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query(
        r#"
        INSERT INTO image_scan (build_id, scanned_at, db_built, runtimes, not_fixable, error)
        VALUES (?1, datetime('now'), ?2, ?3, ?4, NULL)
        ON CONFLICT (build_id) DO UPDATE SET
            scanned_at = datetime('now'), db_built = ?2, runtimes = ?3, not_fixable = ?4,
            error = NULL
        "#,
    )
    .bind(build_id)
    .bind(&summary.db_built)
    .bind(&runtimes)
    .bind(summary.not_fixable)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Keep the last good scan, only record that this one failed.
pub async fn save_scan_error(pool: &SqlitePool, build_id: &str, error: &str) -> Result<()> {
    sqlx::query(
        r#"
        INSERT INTO image_scan (build_id, scanned_at, error) VALUES (?1, datetime('now'), ?2)
        ON CONFLICT (build_id) DO UPDATE SET scanned_at = datetime('now'), error = ?2
        "#,
    )
    .bind(build_id)
    .bind(error)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn create(pool: &SqlitePool, input: CreateImage) -> Result<Image> {
    let name = refs::parse(&input.name)?.name;
    let id = new_id();
    sqlx::query("INSERT INTO image (id, name, description) VALUES (?1, ?2, ?3)")
        .bind(&id)
        .bind(&name)
        .bind(&input.description)
        .execute(pool)
        .await?;
    get(pool, &id).await
}

pub async fn update(pool: &SqlitePool, id: &str, input: UpdateImage) -> Result<Image> {
    let existing = get(pool, id).await?;
    let description = input.description.or(existing.description);
    sqlx::query(
        r#"
        UPDATE image
        SET description = ?1, updated_at = datetime('now')
        WHERE id = ?2
        "#,
    )
    .bind(&description)
    .bind(id)
    .execute(pool)
    .await?;
    get(pool, id).await
}

pub async fn delete(pool: &SqlitePool, id: &str) -> Result<()> {
    let result = sqlx::query("DELETE FROM image WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(Error::NotFound(format!("Image with id '{id}' not found")));
    }
    Ok(())
}

pub async fn for_application(
    pool: &SqlitePool,
    application_id: &str,
) -> Result<Vec<ImageRelation>> {
    Ok(sqlx::query_as::<_, ImageRelation>(
        r#"
        SELECT i.id, i.name, ai.tag, ai.notes AS relation_notes
        FROM image i
        JOIN application_image ai ON ai.image_id = i.id
        WHERE ai.application_id = ?1
        ORDER BY i.name COLLATE NOCASE
        "#,
    )
    .bind(application_id)
    .fetch_all(pool)
    .await?)
}

pub async fn for_service(pool: &SqlitePool, service_id: &str) -> Result<Vec<ImageRelation>> {
    Ok(sqlx::query_as::<_, ImageRelation>(
        r#"
        SELECT i.id, i.name, si.tag, si.notes AS relation_notes
        FROM image i
        JOIN service_image si ON si.image_id = i.id
        WHERE si.service_id = ?1
        ORDER BY i.name COLLATE NOCASE
        "#,
    )
    .bind(service_id)
    .fetch_all(pool)
    .await?)
}

async fn applications_of(pool: &SqlitePool, image_id: &str) -> Result<Vec<ImageUser>> {
    Ok(sqlx::query_as::<_, ImageUser>(
        r#"
        SELECT a.id, a.name, a.environment, a.status, ai.tag, ai.notes AS relation_notes
        FROM application a
        JOIN application_image ai ON ai.application_id = a.id
        WHERE ai.image_id = ?1
        ORDER BY a.name COLLATE NOCASE
        "#,
    )
    .bind(image_id)
    .fetch_all(pool)
    .await?)
}

async fn services_of(pool: &SqlitePool, image_id: &str) -> Result<Vec<ImageUser>> {
    Ok(sqlx::query_as::<_, ImageUser>(
        r#"
        SELECT s.id, s.name, s.environment, s.status, si.tag, si.notes AS relation_notes
        FROM service s
        JOIN service_image si ON si.service_id = s.id
        WHERE si.image_id = ?1
        ORDER BY s.name COLLATE NOCASE
        "#,
    )
    .bind(image_id)
    .fetch_all(pool)
    .await?)
}

/// Link (or re-link with a new tag and notes) an image to an application. The tag becomes
/// a followed tag.
pub async fn link_application(
    pool: &SqlitePool,
    application_id: &str,
    image_id: &str,
    tag: Option<&str>,
    notes: Option<&str>,
) -> Result<()> {
    crate::service::application::get(pool, application_id).await?;
    get(pool, image_id).await?;
    let tag = tag.filter(|t| !t.is_empty()).unwrap_or("latest");
    ensure_tag(pool, image_id, tag).await?;
    sqlx::query(
        r#"
        INSERT INTO application_image (application_id, image_id, tag, notes)
        VALUES (?1, ?2, ?3, ?4)
        ON CONFLICT (application_id, image_id)
        DO UPDATE SET tag = ?3, notes = ?4, updated_at = datetime('now')
        "#,
    )
    .bind(application_id)
    .bind(image_id)
    .bind(tag)
    .bind(notes)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn unlink_application(
    pool: &SqlitePool,
    application_id: &str,
    image_id: &str,
) -> Result<()> {
    let result =
        sqlx::query("DELETE FROM application_image WHERE application_id = ?1 AND image_id = ?2")
            .bind(application_id)
            .bind(image_id)
            .execute(pool)
            .await?;
    if result.rows_affected() == 0 {
        return Err(Error::NotFound("Relationship not found".to_string()));
    }
    Ok(())
}

/// Link (or re-link with a new tag and notes) an image to a service. The tag becomes
/// a followed tag.
pub async fn link_service(
    pool: &SqlitePool,
    service_id: &str,
    image_id: &str,
    tag: Option<&str>,
    notes: Option<&str>,
) -> Result<()> {
    crate::service::service::get(pool, service_id).await?;
    get(pool, image_id).await?;
    let tag = tag.filter(|t| !t.is_empty()).unwrap_or("latest");
    ensure_tag(pool, image_id, tag).await?;
    sqlx::query(
        r#"
        INSERT INTO service_image (service_id, image_id, tag, notes)
        VALUES (?1, ?2, ?3, ?4)
        ON CONFLICT (service_id, image_id)
        DO UPDATE SET tag = ?3, notes = ?4, updated_at = datetime('now')
        "#,
    )
    .bind(service_id)
    .bind(image_id)
    .bind(tag)
    .bind(notes)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn unlink_service(pool: &SqlitePool, service_id: &str, image_id: &str) -> Result<()> {
    let result = sqlx::query("DELETE FROM service_image WHERE service_id = ?1 AND image_id = ?2")
        .bind(service_id)
        .bind(image_id)
        .execute(pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(Error::NotFound("Relationship not found".to_string()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::images::test_pool;

    fn new_image(name: &str) -> CreateImage {
        CreateImage {
            name: name.to_string(),
            description: None,
        }
    }

    #[tokio::test]
    async fn create_normalizes_the_name_and_rejects_duplicates() {
        let pool = test_pool().await;
        let php = create(&pool, new_image("php:8.2-fpm")).await.unwrap();
        assert_eq!(php.name, "docker.io/library/php");
        assert!(
            create(&pool, new_image("docker.io/library/php"))
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn update_sets_the_description() {
        let pool = test_pool().await;
        let app = create(&pool, new_image("ghcr.io/ghentcdh/dibe"))
            .await
            .unwrap();
        let updated = update(
            &pool,
            &app.id,
            UpdateImage {
                description: Some("Dibe".into()),
            },
        )
        .await
        .unwrap();
        assert_eq!(updated.description.as_deref(), Some("Dibe"));
    }

    #[tokio::test]
    async fn ensure_tag_is_idempotent_and_list_searches() {
        let pool = test_pool().await;
        let image = get_or_create_by_name(&pool, "ghcr.io/ghentcdh/dibe")
            .await
            .unwrap();
        let again = get_or_create_by_name(&pool, "ghcr.io/ghentcdh/dibe")
            .await
            .unwrap();
        assert_eq!(image.id, again.id);
        let first = ensure_tag(&pool, &image.id, "0.96").await.unwrap();
        let second = ensure_tag(&pool, &image.id, "0.96").await.unwrap();
        assert_eq!(first, second);
        assert_eq!(
            get_with_relations(&pool, &image.id)
                .await
                .unwrap()
                .tags
                .len(),
            1
        );

        let params = PaginationParams {
            search: Some("dibe".into()),
            ..Default::default()
        };
        assert_eq!(list(&pool, &params).await.unwrap().total, 1);
        delete(&pool, &image.id).await.unwrap();
        assert!(get(&pool, &image.id).await.is_err());
    }

    #[tokio::test]
    async fn links_follow_the_tag_and_show_on_both_sides() {
        let pool = test_pool().await;
        sqlx::query("INSERT INTO application (id, name) VALUES ('app-1', 'Dibe')")
            .execute(&pool)
            .await
            .unwrap();
        let image = get_or_create_by_name(&pool, "ghcr.io/ghentcdh/dibe")
            .await
            .unwrap();

        link_application(&pool, "app-1", &image.id, Some("0.96"), None)
            .await
            .unwrap();
        link_application(&pool, "app-1", &image.id, Some("0.97"), Some("prd"))
            .await
            .unwrap();

        let links = for_application(&pool, "app-1").await.unwrap();
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].tag, "0.97");
        assert_eq!(links[0].relation_notes.as_deref(), Some("prd"));

        let detail = get_with_relations(&pool, &image.id).await.unwrap();
        assert_eq!(detail.applications.len(), 1);
        // both tags stay followed: the old one may still run somewhere until the next poll
        assert_eq!(detail.tags.len(), 2);

        unlink_application(&pool, "app-1", &image.id).await.unwrap();
        assert!(unlink_application(&pool, "app-1", &image.id).await.is_err());
    }

    #[tokio::test]
    async fn records_builds_tags_and_bases() {
        let pool = test_pool().await;
        let php = get_or_create_by_name(&pool, "docker.io/library/php")
            .await
            .unwrap();
        let app = get_or_create_by_name(&pool, "ghcr.io/ghentcdh/dibe")
            .await
            .unwrap();
        let php_tag = ensure_tag(&pool, &php.id, "8.2-fpm").await.unwrap();
        let app_tag = ensure_tag(&pool, &app.id, "0.96").await.unwrap();

        let php_build = build(&pool, &php.id, "sha256:php1", None).await;
        let app_build = insert_build(
            &pool,
            &NewBuild {
                image_id: &app.id,
                digest: "sha256:app1",
                platform_digest: Some("sha256:amd64"),
                created: Some("2026-11-02T10:00:00Z"),
                revision: Some("a1b2c3d"),
                has_provenance: true,
                base: Some(NewBase {
                    tag_id: &php_tag,
                    build_id: &php_build,
                    layers: 1,
                }),
            },
        )
        .await
        .unwrap();
        let same_digest = NewBuild {
            image_id: &app.id,
            digest: "sha256:app1",
            ..Default::default()
        };
        assert!(insert_build(&pool, &same_digest).await.is_err());
        set_tag_build(&pool, &app_tag, &app_build).await.unwrap();

        assert_eq!(
            build_by_digest(&pool, &app.id, "sha256:app1")
                .await
                .unwrap(),
            Some(app_build.clone())
        );
        let detail = build_detail(&pool, &app_build).await.unwrap();
        assert_eq!(detail.platform_digest.as_deref(), Some("sha256:amd64"));
        assert_eq!(
            detail.lineage[0].used.as_ref().unwrap().digest,
            "sha256:php1"
        );
        // php's tag has no build yet
        assert_eq!(detail.base_status, "pending");

        assert_eq!(followed_tags(&pool, None).await.unwrap().len(), 2);
        assert_eq!(followed_tags(&pool, Some(&app.id)).await.unwrap().len(), 1);

        set_image_labels(
            &pool,
            &app.id,
            Some("https://github.com/GhentCDH/dibe"),
            None,
        )
        .await
        .unwrap();
        set_image_labels(
            &pool,
            &app.id,
            None,
            Some("GhentCDH/dibe/.github/workflows/release.yml@refs/tags/v0.96.0"),
        )
        .await
        .unwrap();
        let app = get(&pool, &app.id).await.unwrap();
        assert_eq!(
            app.source_repo.as_deref(),
            Some("https://github.com/GhentCDH/dibe")
        );
        assert!(app.workflow.is_some());

        set_tag_error(&pool, &php_tag, "unauthorized")
            .await
            .unwrap();
        let tags = tag_details(&pool, &php.id).await.unwrap();
        assert_eq!(tags[0].error.as_deref(), Some("unauthorized"));
    }

    #[tokio::test]
    async fn saves_and_replaces_a_scan() {
        let pool = test_pool().await;
        let image = get_or_create_by_name(&pool, "ghcr.io/ghentcdh/dibe")
            .await
            .unwrap();
        let other = get_or_create_by_name(&pool, "docker.io/library/php")
            .await
            .unwrap();
        let tag = ensure_tag(&pool, &image.id, "0.96").await.unwrap();
        let other_tag = ensure_tag(&pool, &other.id, "8.2").await.unwrap();
        let build_id = build(&pool, &image.id, "sha256:app1", None).await;
        let other_build = build(&pool, &other.id, "sha256:php1", None).await;
        set_tag_build(&pool, &tag, &build_id).await.unwrap();
        set_tag_build(&pool, &other_tag, &other_build)
            .await
            .unwrap();
        assert_eq!(scan_targets(&pool, None).await.unwrap().len(), 2);
        assert_eq!(
            scan_targets(&pool, Some(&image.id)).await.unwrap()[0].build_id,
            build_id
        );

        let summary = crate::images::scan::summarize(
            &serde_json::from_str(include_str!("../images/testdata/php.syft.json")).unwrap(),
            &serde_json::from_str(include_str!("../images/testdata/php.grype.json")).unwrap(),
            Some(14),
        );
        save_scan(&pool, &build_id, &summary).await.unwrap();
        save_scan(&pool, &build_id, &summary).await.unwrap();
        let (count,) = sqlx::query_as::<_, (i64,)>("SELECT COUNT(*) FROM image_vulnerability")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 2);

        save_scan_error(&pool, &build_id, "grype failed")
            .await
            .unwrap();
        let (count,) = sqlx::query_as::<_, (i64,)>("SELECT COUNT(*) FROM image_vulnerability")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 2, "an error keeps the last good scan");
    }

    use crate::images::scan::{Category, ScanSummary, Vuln};

    /// Insert a build with only a digest, and optionally its base `(tag, build)`.
    async fn build(
        pool: &SqlitePool,
        image_id: &str,
        digest: &str,
        base: Option<(&str, &str)>,
    ) -> String {
        insert_build(
            pool,
            &NewBuild {
                image_id,
                digest,
                base: base.map(|(tag_id, build_id)| NewBase {
                    tag_id,
                    build_id,
                    layers: 1,
                }),
                ..Default::default()
            },
        )
        .await
        .unwrap()
    }

    fn vuln(id: &str, category: Category, risk: f64, kev: bool) -> Vuln {
        Vuln {
            vuln_id: id.to_string(),
            packages: vec!["pkg".to_string()],
            pkg_type: "deb".to_string(),
            installed: "1".to_string(),
            fixed: "2".to_string(),
            severity: if risk > 50.0 { "Critical" } else { "High" }.to_string(),
            risk,
            kev,
            epss: None,
            category,
            url: None,
        }
    }

    fn scan(vulns: Vec<Vuln>) -> ScanSummary {
        ScanSummary {
            vulns,
            not_fixable: 7,
            runtimes: vec!["php 8.2.35".to_string()],
            db_built: None,
        }
    }

    /// php:8.2-fpm (tag T1) had build P1 and now P2. The app image (tag 0.96, build A) was
    /// built on P1 and is linked to application app-1. Returns A's id.
    async fn seed(pool: &SqlitePool) -> String {
        sqlx::query(
            "INSERT INTO application (id, name, environment) VALUES ('app-1', 'Dibe', 'prd')",
        )
        .execute(pool)
        .await
        .unwrap();
        let php = get_or_create_by_name(pool, "docker.io/library/php")
            .await
            .unwrap();
        let app = get_or_create_by_name(pool, "ghcr.io/ghentcdh/dibe")
            .await
            .unwrap();
        set_image_labels(
            pool,
            &app.id,
            None,
            Some("GhentCDH/dibe/.github/workflows/release.yml@refs/tags/v0.96.0"),
        )
        .await
        .unwrap();
        let t1 = ensure_tag(pool, &php.id, "8.2-fpm").await.unwrap();
        let p1 = build(pool, &php.id, "sha256:p1", None).await;
        let p2 = build(pool, &php.id, "sha256:p2", None).await;
        set_tag_build(pool, &t1, &p2).await.unwrap();
        let a = build(pool, &app.id, "sha256:a", Some((&t1, &p1))).await;
        link_application(pool, "app-1", &app.id, Some("0.96"), None)
            .await
            .unwrap();
        let app_tag = ensure_tag(pool, &app.id, "0.96").await.unwrap();
        set_tag_build(pool, &app_tag, &a).await.unwrap();

        // CVE-1 and CVE-2 in the base, CVE-3 in our own apt layer: system packages.
        // CVE-4 in the lockfile: an app dependency.
        save_scan(
            pool,
            &a,
            &scan(vec![
                vuln("CVE-1", Category::System, 10.0, false),
                vuln("CVE-2", Category::System, 90.0, true),
                vuln("CVE-3", Category::System, 5.0, false),
                vuln("CVE-4", Category::App, 1.0, false),
            ]),
        )
        .await
        .unwrap();
        save_scan(
            pool,
            &p2,
            &scan(vec![vuln("CVE-1", Category::System, 10.0, false)]),
        )
        .await
        .unwrap();
        a
    }

    #[tokio::test]
    async fn unpolled_tags_are_the_never_checked_ones() {
        let pool = test_pool().await;
        let php = get_or_create_by_name(&pool, "docker.io/library/php")
            .await
            .unwrap();
        let checked = ensure_tag(&pool, &php.id, "8.2").await.unwrap();
        let failed = ensure_tag(&pool, &php.id, "8.3").await.unwrap();
        ensure_tag(&pool, &php.id, "8.4").await.unwrap();
        sqlx::query("UPDATE image_tag SET checked_at = datetime('now') WHERE id = ?1")
            .bind(&checked)
            .execute(&pool)
            .await
            .unwrap();
        set_tag_error(&pool, &failed, "denied").await.unwrap();

        let tags: Vec<String> = unpolled_tags(&pool)
            .await
            .unwrap()
            .into_iter()
            .map(|t| t.tag)
            .collect();
        assert_eq!(tags, ["8.4"]);
    }

    #[tokio::test]
    async fn unpolled_base_tag_is_pending_not_current() {
        let pool = test_pool().await;
        let a = seed(&pool).await;
        sqlx::query("UPDATE image_tag SET current_build_id = NULL WHERE tag = '8.2-fpm'")
            .execute(&pool)
            .await
            .unwrap();
        let detail = build_detail(&pool, &a).await.unwrap();
        assert_eq!(detail.base_status, "pending");
        assert_eq!(detail.lineage[0].status, "pending");
        assert!(detail.lineage[0].current.is_none());
    }

    #[tokio::test]
    async fn build_detail_has_base_status_and_categories() {
        let pool = test_pool().await;
        let a = seed(&pool).await;
        let detail = build_detail(&pool, &a).await.unwrap();
        assert_eq!(
            detail.base.as_deref(),
            Some("docker.io/library/php:8.2-fpm")
        );
        assert_eq!(detail.base_status, "behind");
        assert!(detail.behind_since.is_some());
        let [step] = detail.lineage.as_slice() else {
            panic!("one base: {:?}", detail.lineage);
        };
        assert_eq!(
            (step.image_name.as_str(), step.tag.as_str()),
            ("docker.io/library/php", "8.2-fpm")
        );
        assert_eq!(step.used.as_ref().unwrap().digest, "sha256:p1");
        assert_eq!(step.current.as_ref().unwrap().digest, "sha256:p2");
        assert_eq!(step.status, "behind");
        assert_eq!(detail.runtimes, ["php 8.2.35"]);
        assert_eq!(detail.not_fixable, 7);
        let categories: Vec<(&str, &str)> = detail
            .vulnerabilities
            .iter()
            .map(|v| (v.vuln_id.as_str(), v.category.as_str()))
            .collect();
        assert_eq!(
            categories,
            [
                ("CVE-2", "system"),
                ("CVE-1", "system"),
                ("CVE-3", "system"),
                ("CVE-4", "app"),
            ]
        );

        let app = find_by_name(&pool, "ghcr.io/ghentcdh/dibe")
            .await
            .unwrap()
            .unwrap();
        let image = get_with_relations(&pool, &app.id).await.unwrap();
        assert_eq!(
            image.rebuild_command.as_deref(),
            Some("gh workflow run release.yml -R GhentCDH/dibe -f rebuild=true")
        );
        assert!(image.tags[0].build.is_some());
        assert!(image.dependents.is_empty());

        let php = find_by_name(&pool, "docker.io/library/php")
            .await
            .unwrap()
            .unwrap();
        let dependents = dependents_of(&pool, &php.id).await.unwrap();
        let found: Vec<(&str, &str, &str, &str)> = dependents
            .iter()
            .map(|d| {
                (
                    d.image_name.as_str(),
                    d.tag.as_str(),
                    d.base_tag.as_str(),
                    d.status.as_str(),
                )
            })
            .collect();
        assert_eq!(
            found,
            [("ghcr.io/ghentcdh/dibe", "0.96", "8.2-fpm", "behind")]
        );
    }

    #[tokio::test]
    async fn overview_counts_and_filters() {
        let pool = test_pool().await;
        seed(&pool).await;
        let rows = overview(&pool, None, None, false, false).await.unwrap();
        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert_eq!(row.entity_name, "Dibe");
        assert_eq!(row.tag, "0.96");
        assert_eq!(row.fixable, 4);
        assert_eq!(row.fixable_system, 3);
        assert_eq!(row.fixable_app, 1);
        assert_eq!(row.kev, 1);
        assert_eq!(row.critical, 1);
        assert_eq!(row.base_status, "behind");
        assert!(row.rebuild_command.is_some());

        assert_eq!(
            overview(&pool, Some("app-1"), None, true, true)
                .await
                .unwrap()
                .len(),
            1
        );
        assert!(
            overview(&pool, Some("other"), None, false, false)
                .await
                .unwrap()
                .is_empty()
        );
        assert!(
            overview(&pool, None, Some("svc"), false, false)
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn lookup_by_id_and_package() {
        let pool = test_pool().await;
        seed(&pool).await;
        let hits = lookup(&pool, Some("cve-1"), None).await.unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].status, "affected");
        assert_eq!(hits[0].vulnerabilities[0].category, "system");
        assert_eq!(
            lookup(&pool, Some("CVE-404"), None).await.unwrap()[0].status,
            "not affected"
        );
        assert_eq!(
            lookup(&pool, None, Some("PKG")).await.unwrap()[0]
                .vulnerabilities
                .len(),
            4
        );
        assert!(lookup(&pool, None, None).await.is_err());
    }
}
