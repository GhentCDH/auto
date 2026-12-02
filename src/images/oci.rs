//! Reading OCI documents: image indexes, image configs, attestation manifests and SLSA
//! provenance. Pure functions over `serde_json::Value`; the network is in `registry.rs`.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::images::refs;

/// Media types accepted when pulling a manifest.
pub const MANIFEST_TYPES: [&str; 4] = [
    "application/vnd.oci.image.index.v1+json",
    "application/vnd.docker.distribution.manifest.list.v2+json",
    "application/vnd.oci.image.manifest.v1+json",
    "application/vnd.docker.distribution.manifest.v2+json",
];

pub const LABEL_SOURCE: &str = "org.opencontainers.image.source";
pub const LABEL_REVISION: &str = "org.opencontainers.image.revision";
pub const LABEL_CREATED: &str = "org.opencontainers.image.created";
/// Set by GhentCDH's shared publish workflow: the calling workflow,
/// `owner/repo/.github/workflows/file.yml@ref`.
pub const LABEL_WORKFLOW: &str = "org.ghentcdh.image.workflow";

/// BuildKit's own images, which show up in every provenance but are never a base.
const BUILDKIT_IMAGES: [&str; 3] = [
    "docker.io/docker/dockerfile",
    "docker.io/docker/dockerfile-upstream",
    "docker.io/docker/buildkit-syft-scanner",
];

pub fn is_index(manifest: &Value) -> bool {
    manifest.get("manifests").is_some_and(Value::is_array)
}

/// The entries of an image index Auto uses.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct IndexEntries {
    /// Digest of the image manifest for the platform.
    pub image: Option<String>,
    /// Digest of the attestation manifest (SBOM, provenance) of that image.
    pub attestation: Option<String>,
}

/// The image for `platform` (`os/arch`, e.g. `linux/amd64`) and its attestation manifest.
pub fn index_entries(index: &Value, platform: &str) -> IndexEntries {
    let (os, arch) = platform.split_once('/').unwrap_or((platform, ""));
    let manifests = index["manifests"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let image = manifests
        .iter()
        .find(|m| m["platform"]["os"] == os && m["platform"]["architecture"] == arch)
        .and_then(|m| m["digest"].as_str())
        .map(str::to_string);
    let attestation = image.as_deref().and_then(|digest| {
        manifests
            .iter()
            .find(|m| {
                let a = &m["annotations"];
                a["vnd.docker.reference.type"] == "attestation-manifest"
                    && a["vnd.docker.reference.digest"] == digest
            })
            .and_then(|m| m["digest"].as_str())
            .map(str::to_string)
    });
    IndexEntries { image, attestation }
}

/// The parts of an image config Auto uses.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct ImageConfig {
    /// Layer diff ids, oldest first.
    pub diff_ids: Vec<String>,
    pub labels: BTreeMap<String, String>,
    pub created: Option<String>,
}

impl ImageConfig {
    pub fn label(&self, key: &str) -> Option<&str> {
        self.labels.get(key).map(String::as_str)
    }
}

pub fn image_config(config: &Value) -> ImageConfig {
    let diff_ids = config["rootfs"]["diff_ids"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    let labels = config["config"]["Labels"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(key, value)| value.as_str().map(|v| (key.clone(), v.to_string())))
        .collect();
    let created = config["created"].as_str().map(str::to_string);
    ImageConfig {
        diff_ids,
        labels,
        created,
    }
}

/// Digest of the SLSA provenance layer in an attestation manifest.
pub fn provenance_layer(attestation: &Value) -> Option<String> {
    attestation["layers"]
        .as_array()?
        .iter()
        .find(|layer| {
            layer["annotations"]["in-toto.io/predicate-type"]
                .as_str()
                .is_some_and(|t| t.starts_with("https://slsa.dev/provenance/"))
        })
        .and_then(|layer| layer["digest"].as_str())
        .map(str::to_string)
}

/// An image a build used in a `FROM`, read from its provenance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseCandidate {
    /// Normalized name, e.g. `docker.io/library/alpine`.
    pub name: String,
    pub tag: String,
    /// The digest the build resolved the tag to (an index digest for multi-platform images).
    pub digest: String,
}

/// The images a build used, for one platform, from a SLSA v1 (`resolvedDependencies`) or
/// v0.2 (`materials`) provenance statement. BuildKit's own images are left out.
pub fn base_candidates(statement: &Value, platform: &str) -> Vec<BaseCandidate> {
    let predicate = &statement["predicate"];
    predicate["buildDefinition"]["resolvedDependencies"]
        .as_array()
        .or_else(|| predicate["materials"].as_array())
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter_map(|dep| candidate(dep, platform))
        .collect()
}

/// `pkg:docker/alpine@3.24?platform=linux%2Famd64` with `digest.sha256` to a candidate.
fn candidate(dep: &Value, platform: &str) -> Option<BaseCandidate> {
    let uri = dep["uri"].as_str()?.strip_prefix("pkg:docker/")?;
    let (path, query) = uri.split_once('?').unwrap_or((uri, ""));
    let dep_platform = query
        .split('&')
        .find_map(|pair| pair.strip_prefix("platform="))
        .map(|p| p.replace("%2F", "/"));
    if dep_platform.is_some_and(|p| p != platform) {
        return None;
    }
    let (repository, tag) = path.rsplit_once('@')?;
    let name = refs::parse(repository).ok()?.name;
    if BUILDKIT_IMAGES.contains(&name.as_str()) {
        return None;
    }
    let digest = format!("sha256:{}", dep["digest"]["sha256"].as_str()?);
    Some(BaseCandidate {
        name,
        tag: tag.to_string(),
        digest,
    })
}

/// The base among the candidates' layer diff ids: the one whose layers are the longest
/// prefix of the build's layers. A build stage that only shares the first layer (same
/// distro) loses to the real base. Returns the candidate's index and its number of layers.
pub fn pick_base<'a>(
    build: &[String],
    candidates: impl IntoIterator<Item = &'a [String]>,
) -> Option<(usize, usize)> {
    candidates
        .into_iter()
        .enumerate()
        .filter(|(_, layers)| !layers.is_empty() && build.starts_with(layers))
        .max_by_key(|(_, layers)| layers.len())
        .map(|(index, layers)| (index, layers.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fixture(text: &str) -> Value {
        serde_json::from_str(text).expect("valid fixture")
    }

    #[test]
    fn finds_the_platform_image_and_its_attestation() {
        let index = fixture(include_str!("testdata/buildkit.index.json"));
        assert!(is_index(&index));
        let entries = index_entries(&index, "linux/amd64");
        assert_eq!(
            entries.image.as_deref(),
            Some("sha256:7583a0667093d941826bcd1d2878d6a360dfd08a82c93e6d6a6f6cce78801e12")
        );
        assert_eq!(
            entries.attestation.as_deref(),
            Some("sha256:b2692761977c63ef35b8b80b0269cb7311eba56dd108a2d1973019dc4d0ee61a")
        );
        assert_eq!(
            index_entries(&index, "linux/arm64"),
            IndexEntries::default()
        );
    }

    #[test]
    fn reads_layers_labels_and_created() {
        let config = image_config(&fixture(include_str!("testdata/buildkit.config.json")));
        assert_eq!(config.diff_ids.len(), 7);
        assert_eq!(
            config.created.as_deref(),
            Some("2026-11-19T20:09:13.685338261Z")
        );

        let labelled = image_config(&json!({
            "config": { "Labels": { LABEL_SOURCE: "https://github.com/GhentCDH/dibe" } },
            "rootfs": { "diff_ids": ["sha256:a"] }
        }));
        assert_eq!(
            labelled.label(LABEL_SOURCE),
            Some("https://github.com/GhentCDH/dibe")
        );
        assert_eq!(labelled.label(LABEL_WORKFLOW), None);
    }

    #[test]
    fn finds_the_provenance_layer() {
        let attestation = fixture(include_str!("testdata/buildkit.attestation.json"));
        assert_eq!(
            provenance_layer(&attestation).as_deref(),
            Some("sha256:34a6d5dab7a288ffd2be2aa232fc08eb656c491bf862e8d808746a7958286844")
        );
    }

    #[test]
    fn lists_the_images_a_build_used() {
        let statement = fixture(include_str!("testdata/buildkit.provenance.json"));
        let names: Vec<String> = base_candidates(&statement, "linux/amd64")
            .into_iter()
            .map(|c| format!("{}:{}", c.name, c.tag))
            .collect();
        assert_eq!(
            names,
            [
                "docker.io/library/alpine:3.24",
                "docker.io/library/golang:1.27-alpine3.24",
                "docker.io/tonistiigi/binfmt:buildkit-v10.2.3-66",
                "docker.io/tonistiigi/xx:1.10.0",
            ]
        );
    }

    #[test]
    fn skips_other_platforms_and_reads_slsa_v02() {
        let statement = json!({ "predicate": { "materials": [
            { "uri": "pkg:docker/php@8.2-fpm?platform=linux%2Farm64", "digest": { "sha256": "aa" } },
            { "uri": "pkg:docker/php@8.2-fpm?platform=linux%2Famd64", "digest": { "sha256": "bb" } },
            { "uri": "https://github.com/GhentCDH/dibe.git#v1", "digest": { "sha1": "cc" } }
        ] } });
        let candidates = base_candidates(&statement, "linux/amd64");
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].name, "docker.io/library/php");
        assert_eq!(candidates[0].digest, "sha256:bb");
    }

    #[test]
    fn picks_the_longest_layer_prefix() {
        let build = image_config(&fixture(include_str!("testdata/buildkit.config.json")));
        let alpine = image_config(&fixture(include_str!("testdata/alpine.config.json")));
        let golang = image_config(&fixture(include_str!("testdata/golang.config.json")));
        let statement = fixture(include_str!("testdata/buildkit.provenance.json"));
        let found = base_candidates(&statement, "linux/amd64");
        let by_name = |name: &str| {
            found
                .iter()
                .find(|c| c.name.ends_with(name))
                .cloned()
                .unwrap()
        };
        let candidates = [
            (by_name("/golang"), golang.diff_ids),
            (by_name("/alpine"), alpine.diff_ids),
        ];
        let layers = || candidates.iter().map(|(_, layers)| layers.as_slice());
        let (index, count) = pick_base(&build.diff_ids, layers()).expect("a base");
        assert_eq!(candidates[index].0.name, "docker.io/library/alpine");
        assert_eq!(count, 1);
        assert_eq!(pick_base(&build.diff_ids[..0], layers()), None);
    }
}
