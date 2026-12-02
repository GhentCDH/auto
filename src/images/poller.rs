//! Follows image tags: resolves each followed tag to a digest and records new builds with
//! their base image. Runs 30 seconds after start, every `images_poll_hours`, and when
//! `POST /api/images/poll` asks for it.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use sqlx::SqlitePool;
use tokio::sync::Mutex;
use tracing::{info, warn};

use crate::images::oci::{self, LABEL_CREATED, LABEL_REVISION, LABEL_SOURCE, LABEL_WORKFLOW};
use crate::images::registry::{Inspected, Registry};
use crate::images::{MAX_BASE_DEPTH, is_official};
use crate::models::{FollowedTag, PollStatus};
use crate::service::image::{self as images, NewBase, NewBuild};
use crate::{AppState, Result};

/// The poll cycles: they run one at a time (`cycle`), and the counts tell the UI when one is
/// done.
#[derive(Debug, Default)]
pub struct PollState {
    cycle: Mutex<()>,
    running: AtomicUsize,
    finished: AtomicU64,
}

impl PollState {
    pub fn status(&self) -> PollStatus {
        PollStatus {
            running: self.running.load(Ordering::SeqCst) > 0,
            finished: self.finished.load(Ordering::SeqCst),
        }
    }

    /// Count a cycle as running (also while it waits for the one before it) until the guard
    /// drops, also when the cycle panics.
    fn start(self: &Arc<Self>) -> CycleGuard {
        self.running.fetch_add(1, Ordering::SeqCst);
        CycleGuard(Arc::clone(self))
    }
}

struct CycleGuard(Arc<PollState>);

impl Drop for CycleGuard {
    fn drop(&mut self) {
        self.0.finished.fetch_add(1, Ordering::SeqCst);
        self.0.running.fetch_sub(1, Ordering::SeqCst);
    }
}

#[derive(Debug, Default)]
pub struct PollSummary {
    pub tags: usize,
    pub new_builds: usize,
    pub errors: usize,
}

pub fn spawn(state: AppState) {
    if !state.config.images_enabled {
        info!("image tracking is disabled (IMAGES_ENABLED=false)");
        return;
    }
    tokio::spawn(async move {
        let mut wake = state.images_poll_tx.subscribe();
        let every = Duration::from_secs(state.config.images_poll_hours.max(1) * 3600);
        tokio::time::sleep(Duration::from_secs(30)).await;
        loop {
            run_cycle(&state, None).await;
            tokio::select! {
                _ = tokio::time::sleep(every) => {}
                changed = wake.changed() => {
                    if changed.is_err() {
                        return;
                    }
                }
            }
        }
    });
}

/// Clean up, poll all followed tags (or one image's tags), then scan the current builds.
/// Cycles never overlap: the cleanup of one would delete what the other is writing.
pub async fn run_cycle(state: &AppState, image_id: Option<&str>) {
    let poll_state = &state.images_poll_state;
    let _running = poll_state.start();
    let _cycle = poll_state.cycle.lock().await;

    let dir = std::path::Path::new(&state.config.images_dir);
    match crate::images::cleanup::run(&state.pool, dir).await {
        Ok(summary) => info!("image cleanup: {summary:?}"),
        Err(e) => warn!("image cleanup failed: {e}"),
    }
    let registry = Registry::from_config(&state.config);
    match poll(&state.pool, &registry, image_id).await {
        Ok(summary) => info!("image poll: {summary:?}"),
        Err(e) => warn!("image poll failed: {e}"),
    }
    let tools = crate::images::scan::Tools::from_config(&state.config);
    match crate::images::scan::scan_all(&state.pool, &tools, image_id).await {
        Ok(count) => info!("image scan: {count} builds"),
        Err(e) => warn!("image scan failed: {e}"),
    }
}

pub async fn poll(
    pool: &SqlitePool,
    registry: &Registry,
    image_id: Option<&str>,
) -> Result<PollSummary> {
    let mut tags = images::followed_tags(pool, image_id).await?;
    let mut summary = PollSummary::default();
    // New builds can add base tags; those get polled in extra rounds, so a new image has a
    // complete base status after one poll. Every polled tag gets `checked_at`, also on an
    // error, so a round never repeats a tag, and the base depth bounds the rounds.
    for _ in 0..=MAX_BASE_DEPTH {
        if tags.is_empty() {
            break;
        }
        summary.tags += tags.len();
        // one tag at a time: registries rate limit, and there are only a few dozen tags
        for tag in &tags {
            match poll_tag(pool, registry, tag).await {
                Ok(true) => summary.new_builds += 1,
                Ok(false) => {}
                Err(e) => {
                    summary.errors += 1;
                    warn!("{}:{}: {e}", tag.image_name, tag.tag);
                    images::set_tag_error(pool, &tag.tag_id, &e.to_string()).await?;
                }
            }
        }
        tags = images::unpolled_tags(pool).await?;
    }
    Ok(summary)
}

/// Returns true when the tag points to a build Auto had not seen.
async fn poll_tag(pool: &SqlitePool, registry: &Registry, tag: &FollowedTag) -> Result<bool> {
    let digest = registry.digest(&tag.image_name, &tag.tag).await?;
    let (build_id, new) = match images::build_by_digest(pool, &tag.image_id, &digest).await? {
        Some(id) => (id, false),
        None => {
            let chain = read_chain(pool, registry, &tag.image_name, &digest).await?;
            (store_chain(pool, chain).await?, true)
        }
    };
    images::set_tag_build(pool, &tag.tag_id, &build_id).await?;
    Ok(new)
}

/// A new build read from the registry, with the base found for it.
struct ReadBuild {
    name: String,
    digest: String,
    inspected: Inspected,
    has_provenance: bool,
    base: Option<FoundBase>,
}

struct FoundBase {
    name: String,
    tag: String,
    layers: usize,
    /// The base build, when Auto already has it; otherwise it is the next `ReadBuild`.
    known_build: Option<String>,
}

/// Read a new build and its chain of new base builds from the registry, without writing
/// anything: when a read fails, the next poll starts over.
async fn read_chain(
    pool: &SqlitePool,
    registry: &Registry,
    name: &str,
    digest: &str,
) -> Result<Vec<ReadBuild>> {
    let mut chain = Vec::new();
    let mut next = Some((
        name.to_string(),
        digest.to_string(),
        registry.inspect(name, digest).await?,
    ));
    while let Some((name, digest, inspected)) = next.take() {
        // the chain stops at official images, see `is_official`
        let follow = chain.len() < MAX_BASE_DEPTH && !is_official(&name);
        let provenance = match follow {
            true => registry.provenance(&name, &inspected).await?,
            false => None,
        };
        let base = match &provenance {
            Some(statement) => {
                find_base(pool, registry, &inspected.config.diff_ids, statement).await?
            }
            None => None,
        };
        let base = base.map(|(found, new_build)| {
            next = new_build;
            found
        });
        chain.push(ReadBuild {
            name,
            digest,
            inspected,
            has_provenance: provenance.is_some(),
            base,
        });
    }
    Ok(chain)
}

/// The base of a build from its provenance: the candidate whose layers are the longest
/// prefix. Also returns the base build to read next, when Auto does not have it yet.
async fn find_base(
    pool: &SqlitePool,
    registry: &Registry,
    diff_ids: &[String],
    statement: &serde_json::Value,
) -> Result<Option<(FoundBase, Option<(String, String, Inspected)>)>> {
    let candidates = oci::base_candidates(statement, registry.platform());
    let count = candidates.len();
    let mut read = Vec::with_capacity(count);
    for candidate in candidates {
        // a build stage from a registry Auto cannot read (no login) is not a reason to stop
        match registry.inspect(&candidate.name, &candidate.digest).await {
            Ok(inspected) => read.push((candidate, inspected)),
            Err(e) => warn!("base candidate {}:{}: {e}", candidate.name, candidate.tag),
        }
    }
    // none readable at all is most likely a network problem: fail, so the next poll retries
    if read.is_empty() && count > 0 {
        return Err(crate::Error::InternalError(
            "no base candidate could be read".to_string(),
        ));
    }
    let layers = read
        .iter()
        .map(|(_, inspected)| inspected.config.diff_ids.as_slice());
    let Some((index, base_layers)) = oci::pick_base(diff_ids, layers) else {
        return Ok(None);
    };
    let (candidate, inspected) = read.swap_remove(index);
    let known_build = match images::find_by_name(pool, &candidate.name).await? {
        Some(image) => images::build_by_digest(pool, &image.id, &candidate.digest).await?,
        None => None,
    };
    let next = known_build
        .is_none()
        .then(|| (candidate.name.clone(), candidate.digest, inspected));
    let found = FoundBase {
        name: candidate.name,
        tag: candidate.tag,
        layers: base_layers,
        known_build,
    };
    Ok(Some((found, next)))
}

/// Store a chain from the deepest base up, so every build is inserted with its base.
/// Returns the id of the first build.
async fn store_chain(pool: &SqlitePool, chain: Vec<ReadBuild>) -> Result<String> {
    let mut below: Option<String> = None;
    for build in chain.into_iter().rev() {
        let image_id = images::get_or_create_by_name(pool, &build.name).await?.id;
        let base = match &build.base {
            Some(found) => {
                let base_image = images::get_or_create_by_name(pool, &found.name).await?;
                let tag_id = images::ensure_tag(pool, &base_image.id, &found.tag).await?;
                let build_id = found.known_build.clone().or(below.take());
                build_id.map(|build_id| (tag_id, build_id, found.layers as i64))
            }
            None => None,
        };
        let config = &build.inspected.config;
        let id = images::insert_build(
            pool,
            &NewBuild {
                image_id: &image_id,
                digest: &build.digest,
                platform_digest: Some(&build.inspected.platform_digest),
                created: config.label(LABEL_CREATED).or(config.created.as_deref()),
                revision: config.label(LABEL_REVISION),
                has_provenance: build.has_provenance,
                base: base.as_ref().map(|(tag_id, build_id, layers)| NewBase {
                    tag_id,
                    build_id,
                    layers: *layers,
                }),
            },
        )
        .await?;
        images::set_image_labels(
            pool,
            &image_id,
            config.label(LABEL_SOURCE),
            config.label(LABEL_WORKFLOW),
        )
        .await?;
        below = Some(id);
    }
    below.ok_or_else(|| crate::Error::InternalError("empty build chain".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::images::test_pool;

    #[test]
    fn poll_state_counts_running_and_finished_cycles() {
        let state = Arc::new(PollState::default());
        let first = state.start();
        let second = state.start();
        assert!(state.status().running);
        drop(first);
        assert!(state.status().running);
        assert_eq!(state.status().finished, 1);
        drop(second);
        assert!(!state.status().running);
        assert_eq!(state.status().finished, 2);
    }

    /// Run by hand: `cargo test -p auto polls_a_public_image -- --ignored`.
    #[tokio::test]
    #[ignore = "needs network"]
    async fn polls_a_public_image() {
        let pool = test_pool().await;
        let registry = Registry::new(None, "linux/amd64");
        let image = images::get_or_create_by_name(&pool, "docker.io/moby/buildkit")
            .await
            .unwrap();
        images::ensure_tag(&pool, &image.id, "v0.35.1")
            .await
            .unwrap();

        let summary = poll(&pool, &registry, None).await.unwrap();
        assert_eq!(summary.errors, 0, "{summary:?}");

        let detail = images::get_with_relations(&pool, &image.id).await.unwrap();
        let build = detail.tags[0].build.as_ref().expect("a build");
        assert!(build.has_provenance);
        assert!(
            build
                .base
                .as_deref()
                .is_some_and(|base| base.starts_with("docker.io/library/alpine:")),
            "{:?}",
            build.base
        );
        // the base tag was polled in the same cycle
        assert_ne!(build.base_status, "pending");
    }
}
