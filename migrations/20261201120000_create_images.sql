-- Container images. An image is a repository in a registry, named by its normalized
-- reference without tag (`ghcr.io/ghentcdh/dibe`, `docker.io/library/php`). Our own images
-- and the upstream bases they are built on live in the same tables.
CREATE TABLE image (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    description TEXT,
    -- from the label org.opencontainers.image.source of the newest build
    source_repo TEXT,
    -- from the label org.ghentcdh.image.workflow: owner/repo/.github/workflows/file.yml@ref
    workflow TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    created_by TEXT
);

-- A tag Auto follows: one that an application or service uses, or the base of a followed
-- build. current_build_id is the build the tag pointed to at the last poll.
CREATE TABLE image_tag (
    id TEXT PRIMARY KEY,
    image_id TEXT NOT NULL REFERENCES image(id) ON DELETE CASCADE,
    tag TEXT NOT NULL,
    current_build_id TEXT REFERENCES image_build(id) ON DELETE SET NULL,
    checked_at TEXT,
    error TEXT,
    UNIQUE (image_id, tag)
);

-- One concrete build: a digest a tag pointed to, stored with its base once all of it is read.
CREATE TABLE image_build (
    id TEXT PRIMARY KEY,
    image_id TEXT NOT NULL REFERENCES image(id) ON DELETE CASCADE,
    digest TEXT NOT NULL,
    -- the manifest digest for the tracked platform, which registry web pages show
    platform_digest TEXT,
    created TEXT,
    revision TEXT,
    has_provenance INTEGER NOT NULL DEFAULT 0,
    base_tag_id TEXT REFERENCES image_tag(id) ON DELETE SET NULL,
    base_build_id TEXT REFERENCES image_build(id) ON DELETE SET NULL,
    -- how many of this build's layers come from the base
    base_layers INTEGER,
    first_seen TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE (image_id, digest)
);

-- The latest scan of a build. Only vulnerabilities with a fix are stored, one row per id;
-- the rest is a count.
CREATE TABLE image_scan (
    build_id TEXT PRIMARY KEY REFERENCES image_build(id) ON DELETE CASCADE,
    scanned_at TEXT NOT NULL DEFAULT (datetime('now')),
    db_built TEXT,
    sbom_path TEXT,
    -- JSON array of runtimes found in binaries, e.g. ["php 8.2.35"]
    runtimes TEXT NOT NULL DEFAULT '[]',
    not_fixable INTEGER NOT NULL DEFAULT 0,
    error TEXT
);

CREATE TABLE image_vulnerability (
    build_id TEXT NOT NULL REFERENCES image_build(id) ON DELETE CASCADE,
    vuln_id TEXT NOT NULL,
    packages TEXT NOT NULL,
    pkg_type TEXT NOT NULL,
    installed TEXT NOT NULL,
    fixed TEXT NOT NULL,
    severity TEXT NOT NULL,
    risk REAL NOT NULL DEFAULT 0,
    kev INTEGER NOT NULL DEFAULT 0,
    epss REAL,
    -- system (a distro package or runtime, or anything in the base image's layers) or app
    -- (a language package from the image's own lockfiles)
    category TEXT NOT NULL,
    url TEXT,
    PRIMARY KEY (build_id, vuln_id)
);

-- Which image (and tag) an application or service runs.
CREATE TABLE application_image (
    application_id TEXT NOT NULL REFERENCES application(id) ON DELETE CASCADE,
    image_id TEXT NOT NULL REFERENCES image(id) ON DELETE CASCADE,
    tag TEXT NOT NULL DEFAULT 'latest',
    notes TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    PRIMARY KEY (application_id, image_id)
);

CREATE TABLE service_image (
    service_id TEXT NOT NULL REFERENCES service(id) ON DELETE CASCADE,
    image_id TEXT NOT NULL REFERENCES image(id) ON DELETE CASCADE,
    tag TEXT NOT NULL DEFAULT 'latest',
    notes TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    PRIMARY KEY (service_id, image_id)
);

-- The base of every build and whether its base tag moved on since:
--   unknown  no base build (no provenance, or a Docker official image)
--   pending  the base tag was not polled yet
--   current  the base tag still points to the build this one was made on
--   behind   the base tag has a newer build (since behind_since)
CREATE VIEW image_build_base AS
SELECT b.id AS build_id,
       bt.id AS base_tag_id,
       bi.id AS base_image_id,
       CASE WHEN bt.id IS NOT NULL THEN bi.name || ':' || bt.tag END AS base,
       CASE
           WHEN b.base_build_id IS NULL THEN 'unknown'
           WHEN bt.current_build_id IS NULL THEN 'pending'
           WHEN bt.current_build_id = b.base_build_id THEN 'current'
           ELSE 'behind'
       END AS base_status,
       CASE WHEN bt.current_build_id != b.base_build_id THEN cb.first_seen END AS behind_since
FROM image_build b
LEFT JOIN image_tag bt ON bt.id = b.base_tag_id
LEFT JOIN image bi ON bi.id = bt.image_id
LEFT JOIN image_build cb ON cb.id = bt.current_build_id;

CREATE INDEX idx_image_tag_image ON image_tag(image_id);
CREATE INDEX idx_image_build_image ON image_build(image_id);
CREATE INDEX idx_image_vulnerability_vuln ON image_vulnerability(vuln_id);
CREATE INDEX idx_application_image_image ON application_image(image_id);
CREATE INDEX idx_service_image_image ON service_image(image_id);
