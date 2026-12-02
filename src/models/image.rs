use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;

/// Whether the image poller is busy. A client compares `finished` before and after it
/// starts a poll to know when that poll is done.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PollStatus {
    /// A poll and scan cycle runs now.
    pub running: bool,
    /// Cycles finished since the server started.
    pub finished: u64,
}

/// A container image: a repository in a registry, named without tag
/// (`ghcr.io/ghentcdh/dibe`, `docker.io/library/php`).
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct Image {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    /// Source repository, from the label `org.opencontainers.image.source`.
    pub source_repo: Option<String>,
    /// Workflow that built the image, from the label `org.ghentcdh.image.workflow`.
    pub workflow: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub created_by: Option<String>,
}

/// DTO for creating an image
#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateImage {
    /// Image reference, e.g. `ghcr.io/ghentcdh/dibe` or `php` (stored as
    /// `docker.io/library/php`). A tag or digest is ignored.
    #[serde(deserialize_with = "super::trim_str")]
    pub name: String,
    #[serde(default, deserialize_with = "super::trim_opt_str")]
    pub description: Option<String>,
}

/// DTO for updating an image
#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateImage {
    #[serde(default, deserialize_with = "super::trim_opt_str")]
    pub description: Option<String>,
}

/// A followed tag with what the poller needs to know about its image.
#[derive(Debug, Clone, FromRow)]
pub struct FollowedTag {
    pub tag_id: String,
    pub image_id: String,
    pub image_name: String,
    pub tag: String,
}

/// An image an application or service runs, with the tag it uses.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct ImageRelation {
    pub id: String,
    pub name: String,
    pub tag: String,
    pub relation_notes: Option<String>,
}

/// DTO for linking an image to an application or service
#[derive(Debug, Deserialize, ToSchema)]
pub struct LinkImage {
    /// Tag the application or service runs, e.g. `0.96` (default `latest`).
    #[serde(default, deserialize_with = "super::trim_opt_str")]
    pub tag: Option<String>,
    #[serde(default, deserialize_with = "super::trim_opt_str")]
    pub notes: Option<String>,
}

/// An application or service that runs an image.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct ImageUser {
    pub id: String,
    pub name: String,
    pub environment: String,
    pub status: String,
    pub tag: String,
    pub relation_notes: Option<String>,
}

/// Image with related entities
#[derive(Debug, Serialize, ToSchema)]
pub struct ImageWithRelations {
    #[serde(flatten)]
    pub image: Image,
    pub tags: Vec<TagDetail>,
    pub applications: Vec<ImageUser>,
    pub services: Vec<ImageUser>,
    /// Followed tags of images whose current build is built on a tag of this image.
    pub dependents: Vec<ImageDependent>,
    /// `gh workflow run ...` that rebuilds the latest release, when the workflow is known.
    pub rebuild_command: Option<String>,
}

/// A tag of another image (or of this one) whose current build is built on a tag of this
/// image.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct ImageDependent {
    pub image_id: String,
    pub image_name: String,
    pub tag_id: String,
    pub tag: String,
    /// The tag of this image it is built on.
    pub base_tag_id: String,
    pub base_tag: String,
    /// As `BuildDetail::base_status`.
    pub status: String,
    pub behind_since: Option<String>,
}

/// A vulnerability with a fix in a build.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct ImageVulnerability {
    pub vuln_id: String,
    /// Package names, comma separated, e.g. `php-cli, php-fpm`.
    pub packages: String,
    pub pkg_type: String,
    pub installed: String,
    pub fixed: String,
    pub severity: String,
    /// Grype's risk score: severity times chance of exploitation. Sort on this.
    pub risk: f64,
    /// On CISA's list of known exploited vulnerabilities.
    pub kev: bool,
    pub epss: Option<f64>,
    pub url: Option<String>,
    /// `system` (a distro package or runtime, or anything in the base image's layers) or
    /// `app` (a language package from the image's own lockfiles).
    pub category: String,
}

/// A build in full: its base, scan and fixable vulnerabilities.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct BuildDetail {
    pub id: String,
    pub digest: String,
    /// The manifest digest for the tracked platform, which registry web pages show.
    pub platform_digest: Option<String>,
    pub created: Option<String>,
    pub revision: Option<String>,
    pub has_provenance: bool,
    pub first_seen: String,
    /// The base as `name:tag`, when known.
    pub base: Option<String>,
    /// `current`, `behind` (the base tag has a newer build), `pending` (the base tag was not
    /// polled yet) or `unknown` (no base build).
    pub base_status: String,
    /// When the base tag got the newer build.
    pub behind_since: Option<String>,
    /// The base, its base and so on, nearest first.
    #[sqlx(skip)]
    pub lineage: Vec<BaseStep>,
    #[sqlx(json)]
    pub runtimes: Vec<String>,
    pub scanned_at: Option<String>,
    pub scan_error: Option<String>,
    /// Vulnerabilities without a fix (counted, not listed).
    pub not_fixable: i64,
    /// Highest risk first.
    #[sqlx(skip)]
    pub vulnerabilities: Vec<ImageVulnerability>,
}

/// One build, by its digests and build date.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BuildRef {
    pub digest: String,
    pub platform_digest: Option<String>,
    pub created: Option<String>,
}

/// One base in a build's chain: the base tag, the build that was used, and the build the
/// tag points to now.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BaseStep {
    pub image_id: String,
    pub image_name: String,
    pub tag_id: String,
    pub tag: String,
    /// The base build the build above was made on, when known.
    pub used: Option<BuildRef>,
    /// The build the tag points to now.
    pub current: Option<BuildRef>,
    /// As `BuildDetail::base_status`.
    pub status: String,
    pub behind_since: Option<String>,
}

#[derive(Debug, FromRow)]
pub(crate) struct BaseStepRow {
    pub image_id: String,
    pub image_name: String,
    pub tag_id: String,
    pub tag: String,
    pub used_id: Option<String>,
    pub used_digest: Option<String>,
    pub used_platform_digest: Option<String>,
    pub used_created: Option<String>,
    pub current_digest: Option<String>,
    pub current_platform_digest: Option<String>,
    pub current_created: Option<String>,
    pub status: String,
    pub behind_since: Option<String>,
}

/// A followed tag and the build it points to.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TagDetail {
    pub id: String,
    pub tag: String,
    pub checked_at: Option<String>,
    /// The last poll error, e.g. not found or unauthorized.
    pub error: Option<String>,
    pub build: Option<BuildDetail>,
}

/// One application or service and the image tag it runs, with the state of that build.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ImageUsage {
    /// `application` or `service`.
    pub entity_type: String,
    pub entity_id: String,
    pub entity_name: String,
    pub environment: String,
    pub image_id: String,
    pub image_name: String,
    pub tag: String,
    /// The last poll error of this tag.
    pub poll_error: Option<String>,
    pub digest: Option<String>,
    pub built: Option<String>,
    pub base: Option<String>,
    /// As `BuildDetail::base_status`, or `not polled` when this tag has no build yet.
    pub base_status: String,
    pub behind_since: Option<String>,
    pub runtimes: Vec<String>,
    pub scanned_at: Option<String>,
    pub scan_error: Option<String>,
    /// Vulnerabilities with a fix.
    pub fixable: i64,
    /// Of those, in system packages (base image and OS).
    pub fixable_system: i64,
    /// Of those, in app dependencies (lockfiles).
    pub fixable_app: i64,
    /// Of those, known exploited.
    pub kev: i64,
    /// Of those, critical.
    pub critical: i64,
    pub max_risk: f64,
    pub not_fixable: i64,
    pub rebuild_command: Option<String>,
}

/// One application or service in a vulnerability lookup.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct VulnerabilityHit {
    pub entity_type: String,
    pub entity_id: String,
    pub entity_name: String,
    pub environment: String,
    pub image_id: String,
    pub image_name: String,
    pub tag: String,
    /// `affected`, `not affected` or `not scanned`.
    pub status: String,
    /// The matching vulnerabilities (empty unless affected).
    pub vulnerabilities: Vec<ImageVulnerability>,
    pub rebuild_command: Option<String>,
}

#[derive(Debug, FromRow)]
pub(crate) struct UsageRow {
    pub entity_type: String,
    pub entity_id: String,
    pub entity_name: String,
    pub environment: String,
    pub image_id: String,
    pub image_name: String,
    pub workflow: Option<String>,
    pub tag: String,
    pub build_id: Option<String>,
    pub poll_error: Option<String>,
}
