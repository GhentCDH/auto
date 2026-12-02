#import "@preview/fletcher:0.5.8" as fletcher: diagram, edge, node

#set page(width: 32cm, height: auto, margin: 1.5em)
#set par(leading: 1mm)
#set text(font: "IBM Plex Sans")
#show heading.where(level: 1): set block(below: 1.2em)

#let db = (shape: fletcher.shapes.cylinder)
#let storage = (stroke: (thickness: 1pt, dash: "dashed"), corner-radius: 4pt)
#let person = (stroke: 1pt + blue, fill: blue.lighten(90%), shape: fletcher.shapes.pill)
#let clock = (stroke: 1pt + green.darken(30%), fill: green.lighten(90%), shape: fletcher.shapes.pill)
#let auto-edge = (stroke: 1pt + green.darken(30%))
#let manual-edge = (stroke: (paint: blue, thickness: 1pt, dash: "dashed"))
#let data-edge = (stroke: 1pt + luma(40%))
#let small(body) = text(size: 9pt, body)
#let group(clr, label, ..nodes, name: none) = node(
  enclose: nodes.pos(),
  fill: clr.lighten(90%),
  stroke: 1pt + clr.lighten(40%),
  label: align(top, text(fill: clr.darken(50%), label)),
  name: name,
)

#let legend = [
  #grid(
    columns: 8,
    column-gutter: (0.6em, 2em),
    row-gutter: 0.8em,
    align: horizon,
    diagram(edge((0, 0), (1, 0), "->", ..auto-edge)), [automatic],
    diagram(edge((0, 0), (1, 0), "->", ..manual-edge)), [manual, by a person],
    diagram(edge((0, 0), (1, 0), "->", ..data-edge)), [data flow during a build or pull],
    diagram(node-stroke: 1pt, node((0, 0), [person], ..person)), [person],
    diagram(node-stroke: 1pt, node((0, 0), [when], ..clock)), [schedule],
    diagram(node-stroke: 1pt, node((0, 0), `db`, ..db)), [database],
    diagram(node-stroke: 1pt, node((0, 0), `files`, ..storage)), [storage],
  )
]

/// The systems and who triggers what. `flows` is "all", "auto" or "manual":
/// with "auto" or "manual", only those trigger edges are drawn (data edges always).
#let overview(flows: "all") = diagram(
  spacing: (4.5em, 3.5em),
  node-stroke: 1pt,
  edge-stroke: 1pt,
  label-size: 9pt,
  label-sep: 0.15em,

  let show-auto = flows != "manual",
  let show-manual = flows != "auto",

  // PEOPLE
  node((-1.4, 0), [developer], name: <dev>, ..person),
  node((-1.4, 3.2), [admin], name: <admin>, ..person),

  // GITHUB
  group(gray, [GitHub], (0, -0.7), <repo>, <cron>, <wf>),
  node((0, 0), align(center)[`app repo`\ #small[Dockerfile, lockfiles]], name: <repo>),
  node((1.2, 0), [Mon 04:00], name: <cron>, ..clock),
  node((0.6, 1.2), align(center)[`image-publish.yaml`\ #small[shared workflow]], name: <wf>),

  // REGISTRIES
  group(purple, [registries], (2.6, -0.7), <bases>, <reg>),
  node((2.6, 0), align(center)[`upstream bases`\ #small[php, python, node, ...]], name: <bases>),
  node((2.6, 1.2), align(center)[`our images`\ #small[ghcr.io, docker.io]\ #small[with provenance, SBOM]], name: <reg>, ..storage),

  // UGENT
  group(orange, [UGent], (4.9, 0.25), <nexus>, <nomad>, <dock>),
  node((4.2, 1.2), align(center)[`Nexus`\ #small[pull-through proxy]], name: <nexus>),
  node((4.2, 2.4), align(center)[`Nomad`\ #small[force_pull]], name: <nomad>),
  node((5.6, 2.4), align(center)[`docker hosts`\ #small[gcdhdockprd1]\ #small[gcdhdockqas1]], name: <dock>),

  // AUTO
  group(teal, [Auto], (1.3, 2.5), <ui>, <autodb>, <poller>, <scanner>, <sbom>),
  node((0, 3.2), align(center)[`web, CLI, MCP`], name: <ui>),
  node((1.3, 3.2), `auto db`, name: <autodb>, ..db),
  node((2.6, 3.2), align(center)[`image poller`\ #small[background task]], name: <poller>),
  node((2.6, 4.3), align(center)[`syft` + `grype`], name: <scanner>),
  node((1.3, 4.3), `SBOMs`, name: <sbom>, ..storage),

  // DATA FLOWS (always drawn)
  edge(<wf>, <bases>, "<-", label: [pull `FROM`], ..data-edge),
  edge(<wf>, <reg>, "->", label: [push], ..data-edge),
  edge(<reg>, <nexus>, "->", label: [cache ≤ 24 h], ..data-edge),
  edge(<nexus>, <nomad>, "->", label: [pull on start], label-pos: 0.75, ..data-edge),
  edge(<reg.south-east>, (3.6, 1.8), (5.6, 1.8), <dock>, "->", label: [pull on `compose up`], label-pos: 0.62, label-side: left, ..data-edge),
  edge(<ui>, <autodb>, "<->", ..data-edge),
  edge(<poller>, <autodb>, "->", ..data-edge),
  edge(<scanner>, <sbom>, "<->", ..data-edge),

  // AUTOMATIC
  ..if show-auto {
    (
      edge(<repo>, <wf>, "->", label: [tag `v*`], ..auto-edge),
      edge(<cron>, <wf>, "->", label: [rebuild], ..auto-edge),
      edge(<poller>, <reg>, "->", label: [daily: digests,\ labels, provenance], label-side: right, ..auto-edge),
      edge(<poller.north-east>, (3.3, 3.0), (3.3, 0), <bases>, "->", label: [daily: current\ base digests], label-pos: 0.6, ..auto-edge),
      edge(<poller>, <scanner>, "->", label: [SBOM new,\ rescan all], ..auto-edge),
    )
  } else { () },

  // MANUAL
  ..if show-manual {
    (
      edge(<dev>, <repo>, "->", label: [push tag,\ update lockfile], ..manual-edge),
      edge(<admin>, <ui>, "->", label: [ask, link\ app ↔ image], ..manual-edge),
      edge(<admin>, (-1.4, 1.2), <wf>, "->", label: [`gh workflow run`\ `-f rebuild=true`], label-pos: 0.3, ..manual-edge),
      edge(<admin.south>, (-1.4, 5.0), (4.2, 5.0), <nomad>, "->", label: [restart job / `compose up`], label-pos: 0.5, ..manual-edge),
      edge((4.2, 5.0), (5.6, 5.0), <dock>, "->", ..manual-edge),
    )
  } else { () },
)

/// What Auto stores. New entities are teal, existing ones gray.
#let data-model = diagram(
  spacing: (4em, 2.5em),
  node-stroke: 1pt,
  edge-stroke: 1pt,
  label-size: 9pt,
  node-inset: 8pt,

  let entity(pos, title, fields, name, existing: false) = node(
    pos,
    align(left)[*#title*\ #small(fields)],
    name: name,
    corner-radius: 4pt,
    fill: if existing { luma(95%) } else { teal.lighten(90%) },
    stroke: if existing { 1pt + luma(60%) } else { 1pt + teal.darken(20%) },
  ),

  entity((0, 0), [application / service], [existing entities], <app>, existing: true),
  entity(
    (4, 0),
    [image],
    [
      `ref` repository in a registry\
      `source_repo`, `workflow` from labels\
      #h(1em) (empty for upstream images)
    ],
    <image>,
  ),
  entity(
    (2, 0),
    [image_tag],
    [
      `image`, `tag`\
      `current_build` → image_build\
      `checked_at`
    ],
    <tag>,
  ),
  entity(
    (2, 2),
    [image_build],
    [
      `image`, `digest`, `platform_digest`\
      `created`, `revision` from labels\
      `base_tag` → image_tag\
      `base_build` → image_build\
      `base_layers` (count)\
      `first_seen`
    ],
    <build>,
  ),
  entity(
    (4, 2),
    [scan],
    [
      `scanned_at`, `grype_db_date`, `runtimes`\
      SBOM file per digest (Syft JSON, made once)\
      `not_fixable` count only
    ],
    <scan>,
  ),
  entity(
    (4, 3.3),
    [vulnerability],
    [
      only fixable rows, one per CVE\
      `cve`, `packages` (php-cli, php-fpm)\
      `type` deb / binary / python / php ...\
      `installed`, `fixed`\
      `severity`, `risk`, `kev`, `epss`\
      `category` system / app
    ],
    <vuln>,
  ),

  edge(<app>, <tag>, "-|>", label: [uses], label-side: left),
  edge(<tag>, <image>, "-|>", label: [of], label-side: left),
  edge(<tag>, <build>, "-|>", label: [points to now], label-side: left, bend: 25deg),
  edge(<build>, <tag>, "-|>", label: [`base_tag`], label-side: left, bend: 25deg),
  edge(<build.west>, (1.1, 2), (1.1, 2.9), (2, 2.9), <build.south>, "-|>", label: [`base_build`], label-pos: 0.3, label-side: right),
  edge(<build>, <scan>, "-|>", label: [latest scan], label-side: left),
  edge(<scan>, <vuln>, "-|>", label: [rows], label-side: left),
)

/// The same tables hold upstream and own images (example data).
#let model-example = {
  let t(..args) = table(stroke: 0.5pt + luma(70%), inset: 5pt, ..args)
  set text(size: 9pt)
  grid(
    columns: 3,
    column-gutter: 1.5em,
    [
      *image*
      #t(
        columns: 3,
        table.header([*id*], [*ref*], [*source_repo*]),
        [I1], [`docker.io/library/php`], [],
        [I2], [`ghcr.io/ghentcdh/dibe`], [`GhentCDH/dibe`],
      )
      *image_tag*
      #t(
        columns: 4,
        table.header([*id*], [*image*], [*tag*], [*current_build*]),
        [T1], [I1], [`8.2-fpm`], [B2],
        [T2], [I2], [`0.96`], [B3],
      )
    ],
    [
      *image_build*
      #t(
        columns: 5,
        table.header([*id*], [*image*], [*digest*], [*base_tag*], [*base_build*]),
        [B1], [I1], [`sha256:a1…`], [], [],
        [B2], [I1], [`sha256:b2…`], [], [],
        [B3], [I2], [`sha256:c3…`], [T1], [B1],
      )
    ],
    [
      *reading it*

      `dibe:0.96` points to B3.\
      B3 was built on B1.\
      `php:8.2-fpm` points to B2 now.\
      B1 ≠ B2, so B3's base is *behind*:\
      a rebuild picks up B2.
    ],
  )
}

/// How the base image of a new build is found.
#let base-flow = diagram(
  spacing: (5em, 3em),
  node-stroke: 1pt,
  edge-stroke: 1pt,
  label-size: 9pt,
  node-corner-radius: 4pt,

  let step(pos, body, name) = node(pos, align(center, body), name: name, width: 22em),
  let ask(pos, body, name) = node(pos, align(center, body), name: name, shape: fletcher.shapes.diamond, fill: yellow.lighten(85%)),
  let end(pos, body, name, clr) = node(pos, align(center, body), name: name, fill: clr.lighten(85%), width: 22em),

  step((0, 0), [poller: tag `dibe:0.96` points to\ a digest Auto has not seen], <new>),
  step((0, 1), [read the image config:\ layers and labels], <cfg>),
  ask((0, 2.2), [provenance?], <prov>),
  step((0, 3.4), [provenance lists every image used in a `FROM`\ #small[(build stages too, e.g. `node`, `uv`)]], <list>),
  step((0, 4.5), [pick the one whose layers are the first layers of the build\ #small[(exact match, no guessing)]], <pick>),
  end((0, 5.6), [store the build with `base_tag`, `base_build`, `base_layers` #small[(only when all reads worked; else the next poll tries again)]], <store>, teal),
  end((1, 2.2), [base "unknown"], <manual>, gray),
  step((1, 5.6), [the base tag and build are normal rows; a new base build gets the same treatment, up to 3 deep. The chain stops at Docker official images. New base tags are polled in the same cycle.], <basetag>),

  edge(<new>, <cfg>, "->"),
  edge(<cfg>, <prov>, "->"),
  edge(<prov>, <list>, "->", label: [yes]),
  edge(<prov>, <manual>, "->", label: [no: not built with\ the shared workflow], label-side: left),
  edge(<list>, <pick>, "->"),
  edge(<pick>, <store>, "->"),
  edge(<store>, <basetag>, "->"),
)

/// How a Grype scan of one build becomes a short list in two groups.
#let category-flow = diagram(
  spacing: (2.5em, 2.2em),
  node-stroke: 1pt,
  edge-stroke: 1pt,
  label-size: 9pt,
  node-corner-radius: 4pt,

  let step(pos, body, name) = node(pos, align(center, body), name: name, width: 30em),
  let res(pos, body, name, clr) = node(pos, align(center, body), name: name, fill: clr.lighten(85%), width: 16em),

  step((1, 0), [Grype scans the stored SBOM of the build #small[(about 900 rows for `lab_php`)]], <scan>),
  step((1, 1), [keep rows with a fixed version; count the rest #small[(no fix, `won't fix`)]], <fixable>),
  step((1, 2), [one row per CVE #small[(`php-cli` and `php-fpm` are one PHP)]; sort by `risk`, flag `kev`], <dedupe>),
  step((1, 3), [split by package type and layer], <classify>),
  res((0, 4.4), [*system*\ distro packages, runtimes,\ anything in the base's layers], <system>, orange),
  res((1, 4.4), [*app*\ language packages from\ the image's own lockfiles], <app>, blue),
  res((2, 4.4), [*not fixable*\ a number only,\ not listed], <none>, gray),

  edge(<scan>, <fixable>, "->"),
  edge(<fixable>, <dedupe>, "->"),
  edge(<dedupe>, <classify>, "->"),
  edge(<classify>, <system>, "->"),
  edge(<classify>, <app>, "->"),
  edge(<fixable.east>, (2, 1), <none>, "->", label: [the rest], label-side: left),
)

#let mock(title, body) = block(
  stroke: 1pt + luma(70%),
  radius: 6pt,
  inset: 10pt,
  width: 100%,
  [#text(weight: "bold", title) #v(0.3em) #set text(size: 9pt); #body],
)
#let badge(clr, body) = box(fill: clr.lighten(80%), inset: (x: 4pt, y: 2pt), radius: 3pt, text(size: 8.5pt, fill: clr.darken(40%), body))

= Image tracking: overview

#overview()

#legend

#pagebreak()

= Automatic

#overview(flows: "auto")

#legend

#v(1em)

#table(
  columns: 3,
  stroke: 0.5pt + luma(70%),
  inset: 6pt,
  table.header([*when*], [*what*], [*where*]),
  [tag `vX.Y.Z` pushed], [build and publish `X.Y.Z`, `X.Y`, `X`, `latest` with provenance, SBOM, labels; scan report in the job summary], [GitHub, shared workflow],
  [Monday 04:00], [rebuild the latest release without cache, with a fresh base; push the same tags again], [GitHub, shared workflow],
  [daily], [remove tags nobody runs, builds no tag points to, old scans and SBOMs], [Auto, image poller],
  [daily], [for every followed tag (linked to an app, or the base of a followed build): read the digest; for a new digest read config, labels, provenance; find the base; make an SBOM. Base tags and app tags go through the same loop, in the same cycle.], [Auto, image poller],
  [daily], [rescan all stored SBOMs with Grype and its newest database (no image pulls); store the fixable rows as `system` or `app`], [Auto, image poller],
  [≤ 24 h after a push], [Nexus sees the new digest of a tag], [Nexus],
  [job (re)start], [Nomad pulls the tag again (`force_pull = true`)], [Nomad],
  [nothing], [docker hosts do not pull by themselves; a new image runs only after a manual `compose up`], [docker hosts],
)

#pagebreak()

= Manual

#overview(flows: "manual")

#legend

#v(1em)

#table(
  columns: 3,
  stroke: 0.5pt + luma(70%),
  inset: 6pt,
  table.header([*when*], [*what*], [*where*]),
  [a release], [push tag `vX.Y.Z`], [developer, app repo],
  [Auto shows `app` vulnerabilities], [update the lockfile (`uv lock --upgrade`, `composer update`, ...) and release], [developer, app repo],
  [an app starts to use an image], [link the application to the image and tag (`dibe:0.96`)], [admin, Auto],
  [urgent fix, no wait for Monday], [Auto shows the rebuild command per image: `gh workflow run <workflow> -R <repo> -f rebuild=true`], [admin, Auto + terminal],
  [the fix must run now, Nomad], [restart the job (`nomad job restart`), after Nexus has the new digest], [admin, Nomad],
  [the fix must run now, docker host], [`docker compose up -d --pull always --wait` in the app directory (see "Restart commands")], [admin, docker host],
  [the fixed version is a newer branch (often end of life)], [change `FROM` (e.g. `php:8.1` to `php:8.3`), test, release], [developer, app repo],
  [the base is "unknown"], [move the repo to the shared workflow], [developer or admin],
)

#pagebreak()

= What Auto stores

#data-model

#v(1em)

#model-example

#v(1em)

#grid(
  columns: (auto, 1fr),
  column-gutter: 1em,
  row-gutter: 0.6em,
  [*image*], [One row per repository in a registry: our images and upstream ones (`php`, `python`) alike. `source_repo` and `workflow` come from the labels `org.opencontainers.image.source` and `org.ghentcdh.image.workflow`.],
  [*image_tag*], [A tag that Auto follows: linked to an application, or used as a base by a followed build. `current_build` is the only thing that changes.],
  [*image_build*], [One row per digest. Immutable facts, read once when the digest is new, stored together with the base. A base build is a normal row; old base digests are read by digest when needed.],
  [*base status*], [`current`, `behind` (`build.base_build ≠ build.base_tag.current_build`), `pending` (the base tag was not polled yet) or `unknown` (no provenance, or a Docker official image). One SQL view, `image_build_base`.],
  [*a base*], [Not a flag: an image is a base when a build points to it ("Base image of" on its page). A future shared base (e.g. `ghentcdh/php-base`) has a base itself and dependents, with no extra concepts.],
  [*scan*], [Replaced on every rescan. Syft makes the SBOM once per digest; Grype rescans it with a new database. Only fixable rows are stored, one per CVE; the rest is a count.],
  [*category*], [`system`: distro packages (deb, apk, rpm), runtimes (`binary`), and any package in the first `base_layers` layers (npm's own dependencies in `node`). `app`: language packages from the image's own lockfiles.],
)

#v(0.5em)
Auto stores what the registry has, not what runs. A new build runs after Nexus sees it (≤ 24 h) and the job restarts.

#pagebreak()

= How the base image is found

#base-flow

#v(1em)
The shared workflow writes the facts at build time; Auto only reads them. There is no history of base digests and no layer guessing over unknown images: the provenance gives a short list of exact candidates, and the layers show which one is the final stage.

#pagebreak()

= From scan to a short list

== Why Grype

#grid(
  columns: (1fr, 1fr),
  column-gutter: 2em,
  [
    A scanner finds packages, then looks each one up in its CVE database. The official `php`, `python` and `node` images compile the runtime from source (`make install`), so it is in no package database. Trivy does not see it. Grype (with Syft) reads the version from the binary itself:

    #block(fill: luma(96%), inset: 8pt, radius: 4pt, width: 100%, text(size: 9pt)[```
    NAME     INSTALLED  FIXED IN                          TYPE    VULNERABILITY
    php-cli  8.2.35     *8.2.36, 8.3.37, 8.4.28, 8.5.13   binary  CVE-2026-115560
    ```])

    `FIXED IN` has the fix per branch; `*` marks the one for the installed branch. So a PHP CVE is a normal row with a fixed version, like an openssl CVE. No minimum versions to type in.
  ],
  [
    #table(
      columns: 3,
      stroke: 0.5pt + luma(70%),
      inset: 6pt,
      table.header([*how the software got in*], [*Trivy*], [*Grype*]),
      [compiled from source by an official image (php, python, node)], [no], [yes (`binary`)],
      [package manager (apt, apk)], [yes], [yes],
      [lockfile (composer, uv, npm)], [yes], [yes],
    )
    #v(0.5em)
    Grype also gives `risk` (severity × chance of exploit), `kev` (on CISA's list of known exploited vulnerabilities) and `epss`. It sorts by `risk`.

    Syft makes the SBOM once per digest (with the layer of each package); Grype rescans that file every day with its newest database. No image pulls after the first.
  ],
)

#v(1em)

== From 900 rows to two short lists

#align(center, category-flow)

#v(1em)

#grid(
  columns: (1.2fr, 1fr),
  column-gutter: 2em,
  [
    `lab_php` (`php:8.2-fpm`), scanned with Grype:

    #table(
      columns: 3,
      stroke: 0.5pt + luma(70%),
      inset: 5pt,
      table.header([*rows*], [*what*], [*category*]),
      [~12], [PHP CVEs (`php-cli` and `php-fpm` are one row each)], [system],
      [~40], [Debian CVEs with a fixed version (brotli, krb5, libc, zlib, ...)], [system],
      [hundreds], [`(won't fix)`: Debian decided not to fix them in this release], [not fixable],
      [hundreds], [no fix, mostly `Negligible`: gcc, binutils, cpp (build tools the `php` image keeps for extensions)], [not fixable],
    )
  ],
  [
    #v(1.4em)
    Result: *52 system CVEs with a fix, 1 known exploited (libbrotli), 12 PHP*; no app CVEs. Not fixable: about 850.

    Auto does not say how to fix a row; it gives the facts: the category, the installed and fixed version, and whether the base is behind. Sort by `risk`, not severity: the one `kev` row (libbrotli, risk 98.7) matters more than all "High" rows with risk 0.1 together.
  ],
)

#pagebreak()

= "Are all PHP containers built with the fix?"

This is a lookup: `auto vuln CVE-2026-115560` (or `--package php`), the MCP tool `auto_vulnerability`, or the lookup page in the web UI. For each application ↔ image tag, Auto takes the build the tag points to now and its latest scan.

#v(0.5em)
Example result (example data):

#table(
  columns: 6,
  stroke: 0.5pt + luma(70%),
  inset: 6pt,
  table.header([*application*], [*image:tag*], [*base*], [*PHP in build*], [*fixed in*], [*result*]),
  [Bestor], [`bestor-drupal:v2.8.1`], [`php:8.2-apache` current], [8.2.36], [], badge(green)[not affected],
  [RedressHub], [`redresshub:1.1`], [`php:8.2-fpm` behind], [8.2.35], [8.2.36], badge(red)[affected],
  [DBBE], [`dbbe:3.2.11`], [`php:8.1-fpm` current], [8.1.31], [8.2.36 (no 8.1 fix)], badge(red)[affected],
  [Evwrit], [`evwrit:0.96.1`], [unknown], [8.2.30], [8.2.36], badge(red)[affected],
)

#v(0.5em)
Reading it: RedressHub's base is *behind*, so a rebuild picks up the fixed PHP; Auto shows the rebuild command. DBBE's fixed version is on a newer branch (8.1 is end of life), so only a newer `FROM` helps. Evwrit's base is unknown (no provenance): moving the repo to the shared workflow tells.

#pagebreak()

= Frontend

#grid(
  columns: (1fr, 1fr),
  column-gutter: 1.5em,
  row-gutter: 1.5em,
  grid.cell(colspan: 2, mock[Images: one row per application ↔ image tag][
    #table(
      columns: 7,
      stroke: none,
      inset: 4pt,
      table.hline(stroke: 0.5pt + luma(70%)),
      table.header([*application*], [*image:tag*], [*base*], [*runtime*], [*system*], [*app*], [*exploited*]),
      table.hline(stroke: 0.5pt + luma(70%)),
      [RedressHub], [`redresshub:1.1`], [`php:8.2-fpm` #badge(orange)[newer base image]], [php 8.2.35], [50], [2], badge(red)[1],
      [DBBE], [`dbbe:3.2.11`], [`php:8.1-fpm` #badge(green)[no newer base image]], [php 8.1.31], [14], [0], [-],
      [Dibe], [`dibe:0.96`], [`python:3.13-slim` #badge(green)[no newer base image]], [python 3.13.18], [0], [0], [-],
      [Evwrit], [`evwrit:0.96.1`], [- #badge(gray)[base unknown]], [php 8.2.30], [19], [2], [-],
    )
    The runtime comes from the scan (executable `binary` rows). Filters: fixable only, known exploited only, and a search. A click on a row opens the image.
  ]),
  mock[Image detail][
    `ghcr.io/ghentcdh/redresshub` · used by RedressHub (prd)\
    tag `1.1`: build `4f1c...`, built 02/11/2026 · base `php:8.2-fpm` on `9b2e...` #badge(orange)[newer base image since 11/11/2026] · php 8.2.35\
    Base chain: `redresshub:1.1` → `php:8.2-fpm` (used `9b2e...`, tag now `c71a...`)

    #v(0.4em)
    *System packages* 50 #h(1fr) #small[distro packages and runtimes]\
    #h(1em) #badge(red)[exploited] CVE-2026-111497 libbrotli1 → 1.1.0-2+deb13u1 · risk 98.7\
    #h(1em) CVE-2026-115560 php 8.2.35 → 8.2.36 · risk 78.8\
    #h(1em) ... 48 more\
    *App dependencies* 2 #h(1fr) #small[lockfiles]\
    #h(1em) CVE-2026-2222 guzzlehttp/guzzle 7.8.0 → 7.9.2 · risk 0.4\
    850 more without a fix (not listed).

    #v(0.4em)
    Rebuild: `gh workflow run publish.yml -R GhentCDH/redresshub-drupal -f rebuild=true` #badge(gray)[copy]
  ],
  mock[CVE lookup][
    CVE #box(stroke: 0.5pt + luma(60%), inset: 3pt)[CVE-2026-115560] #h(0.5em) #small[(or a package name: `php`, `openssl`)]

    #v(0.3em)
    → the result table of the previous page: per application *affected* (with installed and fixed version, system or app), *not affected* or *not scanned*.

    #v(0.3em)
    The URL holds the input, so a result can be shared. Nothing is saved.
  ],
)

#pagebreak()

= Restart commands

A rebuilt image runs only after the app starts again. Auto's application page shows where each app runs (Nomad, `gcdhdockprd1`, `gcdhdockqas1`); the commands are not in Auto.

#let cmd(body) = block(fill: luma(96%), inset: 8pt, radius: 4pt, width: 100%, text(size: 9.5pt, body))

#grid(
  columns: (1fr, 1fr),
  column-gutter: 2em,
  [
    == Nomad

    *Same tag* (rebuild or moved floating tag such as `0.96`). Wait until Nexus has the new digest (≤ 24 h), then:

    #cmd[```sh
    nomad job restart -namespace <namespace> <job>
    ```]

    With `force_pull = true` every task pulls the tag again. The 5 tasks with `force_pull = false` need a new tag instead.

    *New tag* (`0.96` to `0.97`, `php:8.1` to `php:8.3` after a newer `FROM`): change `image` or `container_tag` in `<job>/<env>.vars.yaml` in `nomad-jobs-ns-ghentcdh`, and deploy the job as usual.
  ],
  [
    == Docker hosts (`gcdhdockprd1`, `gcdhdockqas1`)

    *Same tag*:

    #cmd[```sh
    cd <app directory>
    docker compose up -d --pull always --wait
    docker image prune -f
    ```]

    - `--pull always` pulls every image of the project first.
    - `up -d` recreates *only* the containers whose image changed. No `down` needed: `down` also stops the containers that did not change and removes the network, so the downtime is longer.
    - `--wait` returns when the containers run (or are healthy, if they have a healthcheck) and fails if they do not.
    - `image prune -f` removes the old, now unused image layers.

    *New tag*: change the tag in `compose.yaml` (or in `.env`, if the compose file uses `${IMAGE_TAG}`), then run the same commands.

    *Only one service* of a bigger project:

    #cmd[```sh
    docker compose up -d --pull always --wait <service>
    ```]

    *Check* that the new image runs:

    #cmd[```sh
    docker compose ps --format '{{.Service}} {{.Image}}'
    docker image inspect --format '{{.RepoDigests}}' <image:tag>
    ```]

    The `sha256:...` in `RepoDigests` must match the digest Auto shows for the build.
  ],
)
