//! Image references such as `ghcr.io/ghentcdh/dibe:0.96`, `php:8.2-fpm` or
//! `docker.io/library/php@sha256:...`.

use oci_client::Reference;

use crate::{Error, Result};

/// A reference split into the image name (registry and repository, no tag) and its tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageRef {
    pub name: String,
    pub tag: Option<String>,
}

/// Parse and normalize a reference: `php` becomes `docker.io/library/php` with tag
/// `latest`. A digest is dropped.
pub fn parse(input: &str) -> Result<ImageRef> {
    let reference: Reference = input
        .trim()
        .parse()
        .map_err(|e| Error::ValidationError(format!("invalid image reference `{input}`: {e}")))?;
    Ok(ImageRef {
        name: format!("{}/{}", reference.registry(), reference.repository()),
        tag: reference.tag().map(str::to_string),
    })
}

/// Best effort for the old free-text image references, which were often web links:
/// `https://ghcr.io/x/y`, `hub.docker.com/r/x/y/`, or only a registry with the path in the
/// alias (`url: ghcr.io`, `alias: ghentcdh/dbbe`).
pub fn from_legacy(url: &str, alias: Option<&str>) -> Option<ImageRef> {
    let url = url.trim();
    let url = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url)
        .trim_end_matches('/');
    let candidate = if let Some(rest) = url.strip_prefix("hub.docker.com/r/") {
        format!("docker.io/{rest}")
    } else if let Some(rest) = url.strip_prefix("hub.docker.com/_/") {
        format!("docker.io/library/{rest}")
    } else if !url.contains('/') && url.contains('.') {
        // only a registry: the path is in the alias
        let path = alias.map(str::trim).filter(|a| a.contains('/'))?;
        format!("{url}/{path}")
    } else {
        url.to_string()
    };
    parse(&candidate).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_docker_hub_names() {
        let php = parse("php:8.2-fpm").unwrap();
        assert_eq!(php.name, "docker.io/library/php");
        assert_eq!(php.tag.as_deref(), Some("8.2-fpm"));
        assert_eq!(parse("php").unwrap().tag.as_deref(), Some("latest"));
        assert_eq!(
            parse("mathesar/mathesar").unwrap().name,
            "docker.io/mathesar/mathesar"
        );
    }

    #[test]
    fn keeps_other_registries() {
        let dibe = parse("ghcr.io/ghentcdh/dibe:0.96").unwrap();
        assert_eq!(dibe.name, "ghcr.io/ghentcdh/dibe");
        assert_eq!(dibe.tag.as_deref(), Some("0.96"));
    }

    #[test]
    fn drops_a_digest() {
        let pinned = parse(
            "docker.io/library/php@sha256:ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
        )
        .unwrap();
        assert_eq!(pinned.name, "docker.io/library/php");
        assert_eq!(pinned.tag, None);
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse("Not A Reference!").is_err());
    }

    #[test]
    fn reads_legacy_values() {
        let name = |url: &str, alias: Option<&str>| from_legacy(url, alias).map(|r| r.name);
        assert_eq!(
            name("ghcr.io/ghentcdh/auto", Some("ghentcdh/auto")).as_deref(),
            Some("ghcr.io/ghentcdh/auto")
        );
        assert_eq!(
            name("https://ghcr.io/ghentcdh/auto", Some("ghcr")).as_deref(),
            Some("ghcr.io/ghentcdh/auto")
        );
        assert_eq!(
            name("ghcr.io", Some("ghentcdh/dbbe")).as_deref(),
            Some("ghcr.io/ghentcdh/dbbe")
        );
        assert_eq!(
            name("hub.docker.com/r/mathesar/mathesar", None).as_deref(),
            Some("docker.io/mathesar/mathesar")
        );
        assert_eq!(
            name("hub.docker.com/r/binwiederhier/ntfy/", None).as_deref(),
            Some("docker.io/binwiederhier/ntfy")
        );
        assert_eq!(
            name(
                "https://docker.io/louislam/uptime-kuma",
                Some("uptime-kuma")
            )
            .as_deref(),
            Some("docker.io/louislam/uptime-kuma")
        );
        assert_eq!(
            name("registry.example.org/team/app", None).as_deref(),
            Some("registry.example.org/team/app")
        );
        assert_eq!(name("ghcr.io", None), None);
        assert_eq!(name("not a reference", None), None);
    }
}
