//! Scanning builds: Syft makes the SBOM once, Grype scans it on every cycle. This module
//! runs both tools and turns their JSON into the vulnerabilities Auto stores.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde_json::Value;
use tokio::process::Command;

use crate::{Config, Error, Result};

/// Where a vulnerable package belongs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    /// A distro package or runtime, or anything in the base image's layers.
    System,
    /// A language package from the image's own lockfiles.
    App,
}

impl Category {
    pub fn as_str(self) -> &'static str {
        match self {
            Category::System => "system",
            Category::App => "app",
        }
    }
}

/// One vulnerability with a fix, merged over all packages it was found in.
#[derive(Debug, Clone, PartialEq)]
pub struct Vuln {
    pub vuln_id: String,
    /// Package names, sorted, e.g. `["php-cli", "php-fpm"]`.
    pub packages: Vec<String>,
    pub pkg_type: String,
    pub installed: String,
    pub fixed: String,
    pub severity: String,
    pub risk: f64,
    pub kev: bool,
    pub epss: Option<f64>,
    pub category: Category,
    pub url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScanSummary {
    /// Highest risk first.
    pub vulns: Vec<Vuln>,
    /// Vulnerability ids without a fix (no fix yet, or `wont-fix`).
    pub not_fixable: i64,
    /// Runtimes found in binaries, e.g. `php 8.2.35`, sorted.
    pub runtimes: Vec<String>,
    /// When Grype's vulnerability database was built.
    pub db_built: Option<String>,
}

/// Layer index (oldest first) of every Syft artifact: the earliest layer among its
/// locations.
fn artifact_layers(syft: &Value) -> HashMap<String, usize> {
    let layers: Vec<&str> = syft["source"]["metadata"]["layers"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|layer| layer["digest"].as_str())
        .collect();
    syft["artifacts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|artifact| {
            let id = artifact["id"].as_str()?;
            let layer = earliest_layer(&artifact["locations"], &layers)?;
            Some((id.to_string(), layer))
        })
        .collect()
}

fn earliest_layer(locations: &Value, layers: &[&str]) -> Option<usize> {
    locations
        .as_array()?
        .iter()
        .filter_map(|location| location["layerID"].as_str())
        .filter_map(|id| layers.iter().position(|layer| *layer == id))
        .min()
}

/// Runtimes found in binaries, e.g. `php 8.3.36` or `python 3.13.18`: executable `binary`
/// artifacts with a `pkg:generic/` purl. Skipped: binaries without purl (the Windows
/// launchers pip bundles), shared libraries (Syft reports every PHP extension `.so` with
/// the PHP version), and binaries in dependency folders (e.g. the Dart in `sass-embedded`).
fn runtimes(syft: &Value) -> Vec<String> {
    let mut found: Vec<String> = syft["artifacts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|a| a["type"] == "binary")
        .filter(|a| {
            a["purl"]
                .as_str()
                .is_some_and(|p| p.starts_with("pkg:generic/"))
        })
        .filter(|a| {
            a["locations"][0]["path"]
                .as_str()
                .is_some_and(is_runtime_path)
        })
        .filter_map(|a| {
            Some(format!(
                "{} {}",
                runtime_name(a["name"].as_str()?),
                a["version"].as_str()?
            ))
        })
        .collect();
    found.sort();
    found.dedup();
    found
}

fn is_runtime_path(path: &str) -> bool {
    let file = path.rsplit('/').next().unwrap_or(path);
    let library = file.ends_with(".so") || file.contains(".so.");
    let dependency = ["/node_modules/", "/vendor/", "/site-packages/"]
        .iter()
        .any(|dir| path.contains(dir));
    !library && !dependency
}

/// `php-cli` and `php-fpm` are one PHP.
fn runtime_name(name: &str) -> &str {
    match name {
        "php-cli" | "php-fpm" | "php-cgi" => "php",
        other => other,
    }
}

/// A language package is `app`, unless it is in the base image's layers (npm's own
/// dependencies in `node`, pip's in `python`): that one came with the base.
fn category(layer: Option<usize>, pkg_type: &str, base_layers: Option<usize>) -> Category {
    let in_base = matches!((layer, base_layers), (Some(layer), Some(base)) if layer < base);
    match pkg_type {
        "deb" | "apk" | "rpm" | "binary" => Category::System,
        _ if in_base => Category::System,
        _ => Category::App,
    }
}

/// The fixed version for the installed branch, else all fixed versions.
fn fixed_version(m: &Value) -> String {
    m["matchDetails"]
        .as_array()
        .into_iter()
        .flatten()
        .find_map(|d| d["fix"]["suggestedVersion"].as_str())
        .map(str::to_string)
        .unwrap_or_else(|| {
            m["vulnerability"]["fix"]["versions"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        })
}

/// The scan result of one build: Grype's matches joined with Syft's artifacts.
/// `base_layers` is `image_build.base_layers` (unknown base: `None`).
pub fn summarize(syft: &Value, grype: &Value, base_layers: Option<usize>) -> ScanSummary {
    let layers = artifact_layers(syft);
    let matches = grype["matches"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();

    let mut by_id: BTreeMap<String, Vuln> = BTreeMap::new();
    let mut unfixed: Vec<&str> = Vec::new();
    for m in matches {
        let v = &m["vulnerability"];
        let Some(id) = v["id"].as_str() else {
            continue;
        };
        if v["fix"]["state"] != "fixed" {
            unfixed.push(id);
            continue;
        }
        let artifact = &m["artifact"];
        let package = artifact["name"].as_str().unwrap_or("?");
        let pkg_type = artifact["type"].as_str().unwrap_or("unknown");
        let layer = artifact["id"]
            .as_str()
            .and_then(|aid| layers.get(aid).copied());
        let found_in = category(layer, pkg_type, base_layers);
        let entry = by_id.entry(id.to_string()).or_insert_with(|| Vuln {
            vuln_id: id.to_string(),
            packages: Vec::new(),
            pkg_type: pkg_type.to_string(),
            installed: artifact["version"].as_str().unwrap_or("").to_string(),
            fixed: fixed_version(m),
            severity: v["severity"].as_str().unwrap_or("Unknown").to_string(),
            risk: v["risk"].as_f64().unwrap_or(0.0),
            kev: v["knownExploited"]
                .as_array()
                .is_some_and(|k| !k.is_empty()),
            epss: v["epss"][0]["epss"].as_f64(),
            category: found_in,
            url: v["dataSource"].as_str().map(str::to_string),
        });
        if !entry.packages.iter().any(|p| p == package) {
            entry.packages.push(package.to_string());
        }
        // found in a system package as well (e.g. the base's copy): it counts as system
        if found_in == Category::System {
            entry.category = Category::System;
        }
    }

    unfixed.sort_unstable();
    unfixed.dedup();
    let not_fixable = unfixed
        .iter()
        .filter(|id| !by_id.contains_key(**id))
        .count() as i64;

    let mut vulns: Vec<Vuln> = by_id
        .into_values()
        .map(|mut vuln| {
            vuln.packages.sort();
            vuln
        })
        .collect();
    vulns.sort_by(|a, b| {
        b.risk
            .total_cmp(&a.risk)
            .then_with(|| a.vuln_id.cmp(&b.vuln_id))
    });

    ScanSummary {
        vulns,
        not_fixable,
        runtimes: runtimes(syft),
        db_built: grype["descriptor"]["db"]["status"]["built"]
            .as_str()
            .map(str::to_string),
    }
}

/// A scan of a big image can take a while; a hung tool must not block the poller forever.
const TOOL_TIMEOUT: Duration = Duration::from_secs(30 * 60);

/// The Syft and Grype binaries and their working directory.
pub struct Tools {
    syft: String,
    grype: String,
    dir: PathBuf,
    registry_auth: Option<String>,
    platform: String,
}

impl Tools {
    pub fn from_config(config: &Config) -> Self {
        Self {
            syft: config.syft_path.clone(),
            grype: config.grype_path.clone(),
            dir: PathBuf::from(&config.images_dir),
            registry_auth: config.registry_auth.clone(),
            platform: config.images_platform.clone(),
        }
    }

    /// The SBOM file of a build (it may not exist yet).
    pub fn sbom_path(&self, digest: &str) -> PathBuf {
        self.dir.join(SBOM_DIR).join(sbom_file_name(digest))
    }

    /// Whether both tools can run. A missing tool skips the whole scan with one warning.
    async fn installed(&self) -> bool {
        for tool in [&self.syft, &self.grype] {
            let found = Command::new(tool)
                .arg("version")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .await;
            if let Err(e) = found {
                tracing::warn!("image scan skipped: {tool} cannot run ({e})");
                return false;
            }
        }
        true
    }

    /// Make the SBOM of `name@digest` with Syft. This pulls the image.
    async fn make_sbom(&self, name: &str, digest: &str, config: Option<&Path>) -> Result<()> {
        let file = self.sbom_path(digest);
        if let Some(parent) = file.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let mut command = Command::new(&self.syft);
        command
            .arg(format!("registry:{name}@{digest}"))
            .args(["--platform", &self.platform, "--quiet"])
            .arg("--output")
            .arg(format!("syft-json={}", file.display()))
            .env("SYFT_CHECK_FOR_APP_UPDATE", "false");
        if let Some(config) = config {
            command.arg("--config").arg(config);
        }
        run(&mut command).await?;
        Ok(())
    }

    /// Scan a stored SBOM with Grype. No image pull.
    pub async fn scan_sbom(&self, sbom: &Path) -> Result<Value> {
        let mut command = Command::new(&self.grype);
        command
            .arg(format!("sbom:{}", sbom.display()))
            .args(["--output", "json", "--quiet"])
            .env("GRYPE_DB_CACHE_DIR", self.dir.join("grype-db"))
            .env("GRYPE_CHECK_FOR_APP_UPDATE", "false");
        let stdout = run(&mut command).await?;
        serde_json::from_slice(&stdout)
            .map_err(|e| Error::InternalError(format!("grype output is not JSON: {e}")))
    }

    /// Syft's registry logins, from `registry_auth`, as a config file; none without logins.
    /// JSON is valid YAML, which Syft reads. The file holds tokens, so it is created
    /// readable by the owner only.
    async fn write_syft_config(&self) -> Result<Option<PathBuf>> {
        let Some(config) = syft_config(self.registry_auth.as_deref().unwrap_or_default()) else {
            return Ok(None);
        };
        let file = self.dir.join("syft-config.json");
        tokio::fs::create_dir_all(&self.dir).await?;
        // a new file gets the mode at creation; an old one may have a wider mode
        match tokio::fs::remove_file(&file).await {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
        let mut options = tokio::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        options.mode(0o600);
        let mut out = options.open(&file).await?;
        tokio::io::AsyncWriteExt::write_all(&mut out, config.to_string().as_bytes()).await?;
        Ok(Some(file))
    }
}

/// The SBOM folder inside `images_dir`.
pub const SBOM_DIR: &str = "sboms";

/// The SBOM file name of a digest, in `images_dir/sboms`.
pub fn sbom_file_name(digest: &str) -> String {
    format!("{}.syft.json", digest.replace(':', "-"))
}

/// `{"registry": {"auth": [{authority, username, password}]}}` for every login. Docker Hub
/// gets both of its names. None without logins.
fn syft_config(registry_auth: &str) -> Option<Value> {
    let auth: Vec<Value> = crate::images::registry::parse_logins(registry_auth)
        .into_iter()
        .flat_map(|(host, (username, password))| {
            let hosts = match host.as_str() {
                "docker.io" | "index.docker.io" => {
                    vec!["docker.io".to_string(), "index.docker.io".to_string()]
                }
                _ => vec![host],
            };
            hosts.into_iter().map(move |authority| {
                serde_json::json!({ "authority": authority, "username": username, "password": password })
            })
        })
        .collect();
    (!auth.is_empty()).then(|| serde_json::json!({ "registry": { "auth": auth } }))
}

/// Run a tool, return its stdout, fail with the end of stderr.
async fn run(command: &mut Command) -> Result<Vec<u8>> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let output = tokio::time::timeout(TOOL_TIMEOUT, command.output())
        .await
        .map_err(|_| Error::InternalError("scan tool timed out".to_string()))??;
    if output.status.success() {
        return Ok(output.stdout);
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let start = stderr
        .char_indices()
        .rev()
        .nth(599)
        .map_or(0, |(index, _)| index);
    Err(Error::InternalError(format!(
        "scan tool failed ({}): {}",
        output.status,
        &stderr[start..]
    )))
}

/// Scan the current builds (of every image, or of one): an SBOM when there is none yet,
/// then Grype on every one.
pub async fn scan_all(
    pool: &sqlx::SqlitePool,
    tools: &Tools,
    image_id: Option<&str>,
) -> Result<usize> {
    if !tools.installed().await {
        return Ok(0);
    }
    let config = tools.write_syft_config().await?;
    let targets = crate::service::image::scan_targets(pool, image_id).await?;
    let mut scanned = 0;
    for target in &targets {
        match scan_one(pool, tools, target, config.as_deref()).await {
            Ok(()) => scanned += 1,
            Err(e) => {
                tracing::warn!("scan of {}@{}: {e}", target.image_name, target.digest);
                crate::service::image::save_scan_error(pool, &target.build_id, &e.to_string())
                    .await?;
            }
        }
    }
    Ok(scanned)
}

async fn scan_one(
    pool: &sqlx::SqlitePool,
    tools: &Tools,
    target: &crate::service::image::ScanTarget,
    config: Option<&Path>,
) -> Result<()> {
    let sbom = tools.sbom_path(&target.digest);
    if !tokio::fs::try_exists(&sbom).await? {
        tools
            .make_sbom(&target.image_name, &target.digest, config)
            .await?;
    }
    let grype = tools.scan_sbom(&sbom).await?;
    let syft: Value = serde_json::from_slice(&tokio::fs::read(&sbom).await?)
        .map_err(|e| Error::InternalError(format!("{} is not JSON: {e}", sbom.display())))?;
    let summary = summarize(&syft, &grype, target.base_layers.map(|n| n as usize));
    crate::service::image::save_scan(pool, &target.build_id, &summary).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtimes_skip_libraries_and_dependencies() {
        let binary = |name: &str, version: &str, path: &str| {
            serde_json::json!({
                "type": "binary",
                "name": name,
                "version": version,
                "purl": format!("pkg:generic/{name}@{version}"),
                "locations": [{ "path": path }],
            })
        };
        let syft = serde_json::json!({ "artifacts": [
            binary("php-cli", "8.3.36", "/usr/local/bin/php"),
            binary("php-fpm", "8.3.36", "/usr/local/sbin/php-fpm"),
            binary("gd", "8.3.36", "/usr/local/lib/php/extensions/no-debug-non-zts-20230831/gd.so"),
            binary("dart", "3.7.0", "/app/web/themes/custom/jakarta/node_modules/sass-embedded-linux-musl-x64/dart-sass/src/dart"),
            binary("python", "3.13.18", "/usr/local/bin/python3.13"),
            binary("python", "3.13.18", "/usr/local/lib/libpython3.13.so.1.0"),
        ]});
        assert_eq!(runtimes(&syft), ["php 8.3.36", "python 3.13.18"]);
    }

    fn json(text: &str) -> Value {
        serde_json::from_str(text).expect("valid fixture")
    }

    #[test]
    fn php_image_built_on_php_fpm() {
        let summary = summarize(
            &json(include_str!("testdata/php.syft.json")),
            &json(include_str!("testdata/php.grype.json")),
            Some(14),
        );
        let ids: Vec<&str> = summary.vulns.iter().map(|v| v.vuln_id.as_str()).collect();
        assert_eq!(ids, ["CVE-2026-111497", "CVE-2026-115560"]);

        let brotli = &summary.vulns[0];
        assert!(brotli.kev);
        assert_eq!(brotli.packages, ["libbrotli1"]);
        assert_eq!(brotli.fixed, "1.1.0-2+deb13u1");
        assert_eq!(brotli.category, Category::System);

        let php = &summary.vulns[1];
        assert_eq!(php.packages, ["php-cli", "php-fpm"]);
        assert_eq!(php.pkg_type, "binary");
        assert_eq!(php.installed, "8.2.35");
        assert_eq!(php.fixed, "8.2.36");
        assert_eq!(php.category, Category::System);

        assert_eq!(summary.not_fixable, 2);
        assert_eq!(summary.runtimes, ["php 8.2.35"]);
        assert!(summary.db_built.is_some());
    }

    #[test]
    fn python_app_splits_system_and_app_with_or_without_base() {
        for base_layers in [Some(4), None] {
            let summary = summarize(
                &json(include_str!("testdata/py.syft.json")),
                &json(include_str!("testdata/py.grype.json")),
                base_layers,
            );
            let rows: Vec<(&str, Category)> = summary
                .vulns
                .iter()
                .map(|v| (v.vuln_id.as_str(), v.category))
                .collect();
            assert_eq!(
                rows,
                [
                    ("GHSA-86qp-5c8j-p5mr", Category::App),
                    ("GHSA-7f5h-v6xp-fcq8", Category::App),
                    ("CVE-2026-107784", Category::System),
                    ("CVE-2026-116331", Category::System),
                    ("CVE-2026-6460", Category::System),
                    ("CVE-2025-15367", Category::System),
                ]
            );
            assert_eq!(summary.vulns[0].fixed, "1.0.1");
            assert_eq!(summary.not_fixable, 0);
            assert_eq!(summary.runtimes, ["python 3.13.18"]);
        }
    }

    #[test]
    fn a_language_package_in_the_base_layers_is_system() {
        assert_eq!(category(Some(2), "npm", Some(5)), Category::System);
        assert_eq!(category(Some(7), "npm", Some(5)), Category::App);
        assert_eq!(category(Some(7), "npm", None), Category::App);
        assert_eq!(category(Some(7), "apk", Some(5)), Category::System);
    }

    #[test]
    fn syft_config_lists_every_login() {
        let config = syft_config("ghcr.io=bot:ghp_x;docker.io=me:dckr_y").unwrap();
        let auth = config["registry"]["auth"].as_array().unwrap();
        assert_eq!(auth.len(), 3);
        assert!(
            auth.iter()
                .any(|a| a["authority"] == "index.docker.io" && a["password"] == "dckr_y")
        );
        assert!(syft_config("").is_none());
    }
}
