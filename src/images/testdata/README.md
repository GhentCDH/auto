# Test data for image tracking

Real tool and registry output, trimmed to a few entries per case. Tests load these files with
`include_str!`; do not edit them by hand.

| File | What it is |
| --- | --- |
| `php.syft.json`, `php.grype.json` | Syft SBOM and Grype scan (Syft 1.57.2, Grype 0.122.1) of an image built on `php:8.2-fpm` without provenance. PHP is found as `binary` packages (`php-cli`, `php-fpm`); `libbrotli1` has a known exploited CVE; one `wont-fix` and one `not-fixed` match. All packages are in base layers (2 and 6 of 14). |
| `py.syft.json`, `py.grype.json` | The same for a Python app on `python:3.13-slim` (base: layers 0 to 3 of 12). `python` is a `binary` in layer 2 (base), `libpq5` comes from the app's own `apt-get` layer 4 (os), `starlette` from the venv in layer 5 (app). The `Simple Launcher` rows are Windows launchers bundled by pip and are not runtimes. Names are anonymized. |
| `buildkit.index.json` | Image index of `moby/buildkit:v0.35.1`, trimmed to the `linux/amd64` image and its attestation manifest. |
| `buildkit.manifest.json`, `buildkit.config.json` | That amd64 image manifest and its config (7 layers). |
| `buildkit.attestation.json` | The attestation manifest: two SPDX SBOM layers and one SLSA provenance layer. |
| `buildkit.provenance.json` | The SLSA v1 provenance statement, trimmed to the `pkg:docker` and git dependencies. The final stage is `alpine:3.24`; `golang:1.27-alpine3.24` is a build stage. |
| `alpine.config.json`, `golang.config.json` | Configs (amd64) of those two at the digests in the provenance. Alpine's single layer is the first layer of the buildkit image; golang shares that layer but not the second one. |

Two facts the code depends on:

- For `deb` packages, Syft's primary location is `/var/lib/dpkg/status`, which every
  `apt-get install` layer rewrites. The layer that installed a package is the **earliest**
  layer among all its locations.
- Grype keeps Syft's artifact `id`, and `matchDetails[].fix.suggestedVersion` is the fixed
  version for the installed branch.
