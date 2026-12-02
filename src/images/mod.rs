//! Container image tracking: references, registries, the poller and the scanner.

pub mod backfill;
pub mod cleanup;
pub mod oci;
pub mod poller;
pub mod refs;
pub mod registry;
pub mod scan;

/// An in-memory database with every migration applied, for tests.
///
/// One connection only: every connection to `sqlite::memory:` is its own database.
#[cfg(test)]
pub(crate) async fn test_pool() -> sqlx::SqlitePool {
    use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
    use std::str::FromStr;

    let options = SqliteConnectOptions::from_str("sqlite::memory:")
        .expect("valid url")
        .foreign_keys(false);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .idle_timeout(None)
        .max_lifetime(None)
        .connect_with(options)
        .await
        .expect("in-memory database");
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("migrations");
    sqlx::query("PRAGMA foreign_keys = ON")
        .execute(&pool)
        .await
        .expect("foreign keys on");
    pool
}

/// How many bases deep Auto follows a build (our shared base on `php` on `debian`), and so
/// how long a base chain can be.
pub const MAX_BASE_DEPTH: usize = 3;

/// A Docker official image (`docker.io/library/...`). Auto does not follow their bases:
/// their provenance names Docker's internal staging images (`oisupport/staging-*:<hash>`),
/// tags that never move and hide the real parent.
pub fn is_official(name: &str) -> bool {
    name.starts_with("docker.io/library/")
}

/// The command that rebuilds the latest release of an image, from its
/// `org.ghentcdh.image.workflow` label (`owner/repo/.github/workflows/file.yml@ref`).
pub fn rebuild_command(workflow: &str) -> Option<String> {
    let path = workflow.split('@').next()?;
    let mut parts = path.splitn(3, '/');
    let (owner, repo, file_path) = (parts.next()?, parts.next()?, parts.next()?);
    let file = file_path.rsplit('/').next()?;
    let valid = !owner.is_empty()
        && !repo.is_empty()
        && file_path.starts_with(".github/workflows/")
        && (file.ends_with(".yml") || file.ends_with(".yaml"));
    valid.then(|| format!("gh workflow run {file} -R {owner}/{repo} -f rebuild=true"))
}

#[cfg(test)]
mod tests {
    use super::{is_official, rebuild_command};

    #[test]
    fn tells_official_images() {
        assert!(is_official("docker.io/library/node"));
        assert!(!is_official("docker.io/louislam/uptime-kuma"));
        assert!(!is_official("ghcr.io/library/x"));
    }

    #[test]
    fn builds_the_rebuild_command() {
        assert_eq!(
            rebuild_command("GhentCDH/dibe/.github/workflows/release.yml@refs/tags/v0.96.0")
                .as_deref(),
            Some("gh workflow run release.yml -R GhentCDH/dibe -f rebuild=true")
        );
        assert_eq!(rebuild_command("GhentCDH/dibe"), None);
        assert_eq!(rebuild_command("nonsense"), None);
    }
}
