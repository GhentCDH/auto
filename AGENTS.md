# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

Full-stack IT infrastructure admin tool with a Rust backend (Axum) and Vue 3 frontend. Tracks applications, services, infrastructure, domains, people, network shares, technology stacks, and healthchecks with Uptime Kuma integration. The frontend is compiled and embedded into the Rust binary for single-binary deployment.

## Build Commands

### Using `just` (preferred)

```bash
just dev              # Start both backend + frontend dev server
just watch            # Backend with cargo-watch auto-reload
just watch-frontend   # Frontend build in watch mode (bun run watch)
just create-db        # Create SQLite database and run migrations
just migrate          # Run pending migrations
just reset-db         # Reset database completely
just prepare          # Generate .sqlx query cache for offline compilation
just docker-build     # Build Docker image
just docker-run       # Run Docker container
```

### Manual commands

```bash
cargo build                    # Build backend
cargo run                      # Run server (default: localhost:8080)
cd frontend && bun install     # Install frontend dependencies
cd frontend && bun run dev     # Vite dev server (proxies /api to localhost:8080)
cd frontend && bun run build   # Build to frontend-dist/ (embedded in backend)
cd frontend && bun run format  # Format with Prettier
cd frontend && bun run check   # TypeScript type check (vue-tsc)
```

### Development Workflow

1. `just dev` starts both backend and frontend with Ctrl+C cleanup
2. Vite dev server proxies `/api` requests to the Rust backend on port 8080
3. Before deployment: `cd frontend && bun run build` then rebuild the Rust binary
4. Swagger UI available at `/api/docs` when backend is running

## Architecture

### Backend Layer Pattern

Every entity follows the same three-layer pattern:

1. **`api/{entity}.rs`** - Axum handlers with utoipa OpenAPI annotations. Uses `Query`, `Path`, `State` extractors. Relationship endpoints follow `/{entity}/{id}/{relation}` pattern.
2. **`service/{entity}.rs`** - Business logic with async functions: `list()`, `get()`, `create()`, `update()`, `delete()`, plus relationship CRUD. All use parameterized sqlx queries.
3. **`models/{entity}.rs`** - Four structs per entity: `Entity` (`#[derive(FromRow, Serialize, ToSchema)]`), `CreateEntity`, `UpdateEntity` (all fields optional), `EntityWithRelations` (entity + Vec of related items). Also `EntityRelation` lightweight structs with id, name, and notes.

Shared models: `PaginationParams` (page/per_page/search) and `PaginatedResponse<T>` in `models/mod.rs`.

### AppState

```
AppState {
    pool: SqlitePool,
    config: Config,
    uptime_state: Arc<RwLock<HashMap<...>>>  // In-memory Kuma heartbeats
    uptime_tx: broadcast::Sender             // SSE fan-out for uptime events
    kuma_refresh_tx: watch::Sender<()>       // Signal Kuma poller to reconnect
}
```

### Kuma Integration (`src/kuma.rs`)

Custom Socket.IO client for Uptime Kuma (replaces kuma-client crate due to float deserialization issues). Polls heartbeat data, broadcasts via channel, maintains ~1 hour of heartbeats per monitor in memory. Healthchecks have a `kuma_dirty` flag tracking sync state.

### Image tracking (`src/images/`)

Applications and services link to images (`application_image`, `service_image`, with the tag
they run). `images::poller` runs one cycle at a time (cleanup, poll, scan):

- `images::cleanup` removes tags nobody runs, builds no tag points to, old scans and SBOMs.
- The poll resolves every linked tag and every base tag to a digest (`images::registry`, on
  `oci-client`). For a new digest it reads the build and its chain of new base builds first
  (base from BuildKit's SLSA provenance, `images::oci::pick_base`: the candidate whose layers
  are the longest prefix), then stores them, so a failed read leaves nothing half done. The
  chain stops at Docker official images (`images::is_official`) and at `MAX_BASE_DEPTH`.
  Base tags found in a poll are polled in the same cycle.
- `images::scan` makes an SBOM per build with Syft once (`images_dir/sboms/<digest>`) and
  scans it with Grype every cycle. Only vulnerabilities with a fix are stored, as `system`
  (distro packages, runtimes, anything in the base's layers) or `app` (lockfiles).

The base status (`current`, `behind`, `pending`, `unknown`) is the SQL view
`image_build_base`. Real tool and registry output for tests is in `src/images/testdata/`.
The design is in `docs/image-tracking.typ`.

Config: `REGISTRY_AUTH` (`host=user:token;...`), `IMAGES_ENABLED`, `IMAGES_POLL_HOURS`,
`IMAGES_PLATFORM`, `SYFT_PATH`, `GRYPE_PATH`, `IMAGES_DIR`.

### Frontend Patterns

- **API client** (`api/index.ts`): Namespaced objects (`applicationsApi`, `servicesApi`, etc.) with typed methods. Central `request<T>()` wrapper around fetch.
- **Components**: Reusable `EntityList`, `EntityDetail`, `EntitySelector` in `components/common/`. Separate form components in `components/forms/`. Views in `views/`.
- **Composables**: `useUptime()` manages SSE connection to `/api/healthchecks/uptime/stream` with singleton pattern and auto-cleanup.
- **State**: No global store (no Pinia/Vuex) — components call API directly and use local `ref`/`reactive`.
- **Styling**: Tailwind CSS v4 + DaisyUI 5 component classes. Use DaisyUI semantic classes (e.g., `btn btn-primary`, `card`, `badge`) over raw Tailwind where possible.
- **3D**: Three.js via TresJS for mascot/model viewer.

### Database

- SQLite with sqlx. Migrations in `/migrations/` (auto-run on startup).
- Junction tables for many-to-many relationships (e.g., `application_infra`, `application_service`) with optional `notes` field.
- Healthcheck has XOR constraint: must reference either `application_id` or `service_id`, not both.
- Unique constraints on entity name + environment where applicable.

### Error Handling

`src/error.rs` defines an `Error` enum with `thiserror`. Maps to HTTP status codes via `IntoResponse`: NotFound→404, ValidationError→400, Conflict→409, InternalError→500. SQLx unique constraint violations automatically become 409 Conflict.

### CLI, TUI and MCP client (`auto-cli/`)

Workspace member that builds the `auto` binary (the server binary is
`auto-server`). `auto` alone opens the read-only TUI; subcommands read and
write through the API; `auto mcp` is a stdio MCP server. CLI and MCP share
one generic layer (`auto-cli/src/ops.rs`) over the uniform REST shape
(`/api/{entity}`, `/{id}`, `/{id}/{relation}/{other}`).

The client does not mirror backend fields. `auto-cli/src/openapi.rs` reads
create/update fields, list filters and link relations from `/api/openapi.json`
at runtime, and adds allowed values and defaults from `/api/config`. So:

- Keep request bodies registered as `request_body = ...` in utoipa annotations
  and link routes shaped `/{entity}/{id}/{relation}/{other_id}`, or the CLI
  will not see them.
- `///` doc comments on Create/Update fields show up in `auto schema`.
- The only hand-written entity table is `EntityKind` in
  `auto-cli/src/api/mod.rs` (plus list columns in `auto-cli/src/view.rs`).

The agent plugin lives in `agent/plugin/` (marketplace in
`.claude-plugin/marketplace.json`): the MCP server (`.mcp.json`, runs
`auto mcp`), skills `auto` (which tool answers what), `audit` (compare a
repo's app/service with its record) and `setup` (install, sign in, token,
deploy repos, done by Claude with the user), and hooks that call the hidden
`auto hook session-start|post-edit` (`auto-cli/src/here.rs`). Without the
binary or a server url, the session start hook points Claude at `setup`
(the missing-binary text lives in `hooks/hooks.json`). Setup is
documented in `docs/agents.md`. A test in `auto-cli/src/mcp.rs` fails when an
MCP tool is missing from `skills/auto/SKILL.md`; a new tool that only reads
also belongs in the managed-settings allow list in `docs/agents.md`.

Server and CLI share one version, `[workspace.package] version` in the root
`Cargo.toml`: bump it there for a release. The release workflow builds the
CLI archives that `scripts/install.sh` downloads, and the CLI tells users
when the server is newer (`auto-cli/src/update_check.rs`). The plugin has no
`version` on purpose: Claude Code then tracks the commit SHA, so a pushed
skill change reaches users without a version bump. Do not add one.

## Configuration

Config is loaded by `Config::load()` (`src/config.rs`) via `figment`, layering:
**built-in defaults < `auto.toml` < environment** (env wins). `.env` (falling back
to `dev.env`) is loaded into the process environment first.

Environment variables / core keys:

- `HOST` / `PORT` - Server bind address (default: `0.0.0.0:8080`)
- `DATABASE_URL` - SQLite connection (default: `sqlite://data/data.db`)
- `KUMA_URL` - Uptime Kuma instance URL
- `KUMA_USERNAME` / `KUMA_PASSWORD` - Kuma authentication credentials

## Authentication

In-app auth lives in `src/auth/` (types, argon2 password hashing, server-side
sessions + `HttpOnly` cookie, the `AuthUser` extractor, and session/role
middleware). It replaces the old reverse-proxy Basic Auth. Both password and
OIDC logins normalise into an `AuthUser` and a session row; subsequent requests
carry only the opaque session token. See `AUTHENTICATION.md` for the design.

- **Opt-in.** Auth is enforced only when a login method is enabled
  (`auth_password_enabled` or `auth_oidc_enabled`); both default to false. With
  neither enabled, `api_routes` mounts the data routes unauthenticated and skips
  the session/admin route groups, so the app serves open (proxy-only) as before.
  The frontend mirrors this via `authEnabled` in `useAuth.ts` (no route guards,
  everyone `canEdit`).

- **Roles** (`user_roles`, denormalised onto `sessions`): `admin` (all),
  `editor` (all except `/api/admin/*` user management), `viewer` (read-only).
- **Route tiers** (wired in `src/api/mod.rs`): public (login, logout,
  set-password, reset-request, oidc/*, link, cli/*, config, version, health);
  session-only any-role (`/auth/me`, `/auth/change-password`, `/auth/tokens`);
  data routes (GET any role, mutations editor+ via `require_role`); admin
  (`require_admin`).
- **API tokens** are self-service per-user secrets for non-browser clients (for
  example the TUI). Created/listed/revoked at `/api/auth/tokens`; only a SHA-256
  hash is stored and the plaintext is shown once. `auth_middleware` accepts
  `Authorization: Bearer <token>` alongside the session cookie, resolving the
  owner's live role.
- **Browser (loopback) login** for non-browser clients: `/api/auth/cli/start`
  binds a flow to a loopback port, `/api/auth/cli/authorize` (browser) authorizes
  it after login (password or OIDC) and redirects to the listener with a one-time
  code, and `/api/auth/cli/exchange` trades the code for a normal session token.
  The `cli_flow` cookie carries the flow through the OIDC round-trip.
- **Accounts** are admin-created only (no self-registration). Users set their own
  password via a one-time setup link (`password_setup_tokens`); forgotten-password
  requests (`password_reset_requests`) surface to admins who issue a new link.
- **First admin** is seeded once on startup from `bootstrap_admin_*` when the
  `users` table is empty.
- **OIDC** auto-creates a `viewer` on first login, or routes to account-linking
  when the email matches an existing password account.

Auth config keys (env names; same keys work in `auto.toml`):

- `SESSION_HOURS` - session lifetime in hours (default 168)
- `AUTH_PASSWORD_ENABLED` / `AUTH_OIDC_ENABLED` - which login methods are offered
- `BOOTSTRAP_ADMIN_USERNAME` / `BOOTSTRAP_ADMIN_PASSWORD` - first-admin seed
- `OIDC_ISSUER_URL` / `OIDC_CLIENT_ID` / `OIDC_CLIENT_SECRET` - provider + confidential client
- `OIDC_REDIRECT_URL` - optional; defaults to `base_url` + `auth::oidc::OIDC_CALLBACK_PATH`
  (`/api/auth/oidc/callback`), so it rarely needs setting

The frontend mirrors auth state in `composables/useAuth.ts` (singleton, like
`useConfig.ts`); `router.ts` guards routes; `request()` in `api/index.ts` sends
the cookie and bounces 401s to `/login`.

### Configurable defaults & options (`auto.toml`)

`Config.defaults` and `Config.options` (see `src/config.rs`) make the app
portable across organizations. `[defaults.*]` are the **single source of truth**
for entity-creation defaults: backend create handlers fill omitted fields from
them (so `POST {name}` works), and the same values are served at `GET /api/config`.
`[options.*]` are dropdown value→label maps (order-preserving `IndexMap`).

The frontend fetches `/api/config` once at boot (`composables/useConfig.ts`,
gated in `App.vue`) — forms pre-fill from `defaults`, dropdowns from `options`
(via `values/index.ts`). There is no bundled fallback; the server is authoritative.
See `auto.example.toml` for the full schema. Built-in defaults reproduce prior
behavior, so a missing `auto.toml` changes nothing.

When adding a defaultable field or option list, update both `src/config.rs`
(struct + `Default`) and the frontend `PublicConfig` types in
`frontend/src/types/index.ts`.

## Adding a New Entity

1. Create `src/models/{entity}.rs` with Entity, Create, Update, WithRelations structs
2. Create `src/service/{entity}.rs` with CRUD functions
3. Create `src/api/{entity}.rs` with handler functions and utoipa annotations
4. Add route in `src/api/mod.rs` and register schemas in `src/openapi.rs`
5. Add migration in `/migrations/`
6. Add TypeScript types in `frontend/src/types/index.ts`
7. Add API namespace in `frontend/src/api/index.ts`
8. Add route in `frontend/src/router.ts`, views, and form components
9. Add a variant to `EntityKind` in `auto-cli/src/api/mod.rs` and its list columns in `auto-cli/src/view.rs`
