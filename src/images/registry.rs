//! Reading images from OCI registries (ghcr.io, Docker Hub, any v2 registry).

use std::collections::HashMap;

use oci_client::client::ClientConfig;
use oci_client::secrets::RegistryAuth;
use oci_client::{Client, Reference};
use serde_json::Value;

use crate::images::oci::{self, ImageConfig, MANIFEST_TYPES};
use crate::{Error, Result};

/// What Auto reads of one build.
pub struct Inspected {
    pub config: ImageConfig,
    /// Digest of the attestation manifest (SBOM, provenance), when the image has one.
    pub attestation: Option<String>,
    /// The manifest digest for the platform (the build digest itself for a single image).
    pub platform_digest: String,
}

pub struct Registry {
    client: Client,
    logins: HashMap<String, (String, String)>,
    platform: String,
}

impl Registry {
    pub fn new(registry_auth: Option<&str>, platform: &str) -> Self {
        Self {
            client: Client::new(ClientConfig::default()),
            logins: parse_logins(registry_auth.unwrap_or_default()),
            platform: platform.to_string(),
        }
    }

    pub fn from_config(config: &crate::Config) -> Self {
        Self::new(config.registry_auth.as_deref(), &config.images_platform)
    }

    pub fn platform(&self) -> &str {
        &self.platform
    }

    fn auth(&self, reference: &Reference) -> RegistryAuth {
        match self.logins.get(reference.registry()) {
            Some((user, token)) => RegistryAuth::Basic(user.clone(), token.clone()),
            None => RegistryAuth::Anonymous,
        }
    }

    /// The digest `name:tag` points to now.
    pub async fn digest(&self, name: &str, tag: &str) -> Result<String> {
        let reference = parse_reference(&format!("{name}:{tag}"))?;
        self.client
            .fetch_manifest_digest(&reference, &self.auth(&reference))
            .await
            .map_err(|e| Error::InternalError(format!("{name}:{tag}: {e}")))
    }

    /// The config of the build `name@digest` for the configured platform. The provenance is
    /// read separately (`provenance`), only for the builds whose base Auto looks for.
    pub async fn inspect(&self, name: &str, digest: &str) -> Result<Inspected> {
        let reference = parse_reference(&format!("{name}@{digest}"))?;
        let auth = self.auth(&reference);
        let top = self.manifest(&reference, &auth).await?;
        let (manifest, attestation, platform_digest) = if oci::is_index(&top) {
            let entries = oci::index_entries(&top, &self.platform);
            let image = entries.image.ok_or_else(|| {
                Error::InternalError(format!("{name}@{digest} has no {} image", self.platform))
            })?;
            let manifest = self
                .manifest(&reference.clone_with_digest(image.clone()), &auth)
                .await?;
            (manifest, entries.attestation, image)
        } else {
            (top, None, digest.to_string())
        };
        let config_digest = manifest["config"]["digest"].as_str().ok_or_else(|| {
            Error::InternalError(format!("{name}@{digest}: manifest without config"))
        })?;
        let config = oci::image_config(&self.blob_json(&reference, config_digest).await?);
        Ok(Inspected {
            config,
            attestation,
            platform_digest,
        })
    }

    /// The SLSA provenance statement of an inspected build, when it has one.
    pub async fn provenance(&self, name: &str, inspected: &Inspected) -> Result<Option<Value>> {
        let Some(attestation) = &inspected.attestation else {
            return Ok(None);
        };
        let reference = parse_reference(&format!("{name}@{attestation}"))?;
        let manifest = self.manifest(&reference, &self.auth(&reference)).await?;
        match oci::provenance_layer(&manifest) {
            Some(layer) => Ok(Some(self.blob_json(&reference, &layer).await?)),
            None => Ok(None),
        }
    }

    async fn manifest(&self, reference: &Reference, auth: &RegistryAuth) -> Result<Value> {
        let (bytes, _digest) = self
            .client
            .pull_manifest_raw(reference, auth, &MANIFEST_TYPES)
            .await
            .map_err(|e| Error::InternalError(format!("{}: {e}", reference.whole())))?;
        serde_json::from_slice(&bytes)
            .map_err(|e| Error::InternalError(format!("{}: bad manifest: {e}", reference.whole())))
    }

    /// A JSON blob of the repository of `reference`. `manifest()` has already logged in to
    /// this repository, which `pull_blob` relies on.
    async fn blob_json(&self, reference: &Reference, digest: &str) -> Result<Value> {
        let mut bytes: Vec<u8> = Vec::new();
        self.client
            .pull_blob(reference, digest, &mut bytes)
            .await
            .map_err(|e| {
                Error::InternalError(format!("{}: blob {digest}: {e}", reference.whole()))
            })?;
        serde_json::from_slice(&bytes)
            .map_err(|e| Error::InternalError(format!("blob {digest} is not JSON: {e}")))
    }
}

fn parse_reference(input: &str) -> Result<Reference> {
    input
        .parse()
        .map_err(|e| Error::ValidationError(format!("invalid image reference `{input}`: {e}")))
}

/// `ghcr.io=bot:token;docker.io=bot:token` to host -> (user, token).
pub fn parse_logins(value: &str) -> HashMap<String, (String, String)> {
    value
        .split(';')
        .filter_map(|entry| {
            let (host, login) = entry.trim().split_once('=')?;
            let (user, token) = login.split_once(':')?;
            Some((
                host.trim().to_string(),
                (user.trim().to_string(), token.trim().to_string()),
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_logins() {
        let logins = parse_logins("ghcr.io=bot:ghp_x; docker.io=me:dckr:x ;broken");
        assert_eq!(logins.len(), 2);
        assert_eq!(logins["ghcr.io"], ("bot".to_string(), "ghp_x".to_string()));
        // only the first colon splits: tokens may contain colons
        assert_eq!(
            logins["docker.io"],
            ("me".to_string(), "dckr:x".to_string())
        );
        assert!(parse_logins("").is_empty());
    }

    /// Run by hand: `cargo test -p auto reads_a_public_image -- --ignored`.
    #[tokio::test]
    #[ignore = "needs network"]
    async fn reads_a_public_image() {
        let registry = Registry::new(None, "linux/amd64");
        let digest = registry
            .digest("docker.io/library/alpine", "3.24")
            .await
            .unwrap();
        let inspected = registry
            .inspect("docker.io/library/alpine", &digest)
            .await
            .unwrap();
        assert!(!inspected.config.diff_ids.is_empty());
    }
}
