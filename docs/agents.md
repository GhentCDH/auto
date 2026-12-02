# auto for the terminal and for agents

The `auto` binary is the client for an auto server:

- `auto` opens the read-only TUI.
- `auto <command>` reads and writes through the API (tables on a terminal,
  JSON when piped or with `--json`).
- `auto mcp` runs an MCP server on stdio for agents.

Every request runs as your own account, so you can only do what your role
allows. A viewer can read everything but change nothing.

## What do I need?

| You use | Steps |
|---|---|
| Only the terminal | 1 Install, 2 Sign in, 3 Use it |
| Claude Code | 1, 2 (with the token), and the plugin from step 4, which brings the MCP server, skills and hooks. In an organization with managed settings, the plugin is already installed for you. |
| Claude Desktop, Codex, Cursor or another MCP client | 1, 2 (with the token), and the MCP server from step 5 |

## 1. Install

```bash
curl -fsSL https://raw.githubusercontent.com/GhentCDH/auto/main/scripts/install.sh | sh
```

The script picks the archive for your platform from the latest
[GitHub release](https://github.com/GhentCDH/auto/releases), checks its
SHA-256, and installs `auto` to `~/.local/bin` (set `AUTO_INSTALL_DIR` to
change that). Pass a version to pin one: `sh install.sh v1.15.0`.

Platforms: Linux x86_64 and arm64 (static musl builds), macOS Apple Silicon
and Intel. When the release has no archive for your platform, the script
builds the CLI from the release tag with `cargo` (install it with
[rustup](https://rustup.rs)).

### Updates

The CLI has the same version as the server, because one release builds both.
Once a day, `auto` compares its version with the server's. When the server is
newer, it prints a note with the install command. Run that command again to
update.

Most server releases need no CLI update: fields, allowed values and link
relations are read from the server at runtime. Update when you want new
commands or fixes.

## 2. Sign in

```bash
auto login --url auto.example.org   # saves the URL, opens the browser
auto whoami
```

`auto login` works for password and SSO accounts. The session lasts the
server's `SESSION_HOURS` (default 7 days), counted from the login: using it
does not extend it.

Agents and MCP clients should use a personal API token, which does not expire
unless you ask it to:

```bash
auto token create "claude laptop" --save    # stored in ~/.config/auto/config.toml
```

You can list and revoke tokens with `auto token list` / `auto token revoke <id>`,
or in the web UI under Settings. A token has the role of its owner. For an
agent that should only read, create the token on a viewer account.

Configuration is read from `~/.config/auto/config.toml` (`url`, `token`), and
the environment variables `AUTO_URL` and `AUTO_TOKEN` override it.

If you used the older `auto-tui`, move its config once; it is not read
anymore:

```bash
mv ~/.config/auto-tui ~/.config/auto
```

## 3. Use it

```bash
auto search wiki
auto list apps -F environment=prd -F status=active
auto get infra vm-web-01               # by id, id prefix or exact name
auto schema applications               # fields, defaults, allowed values, links
auto create people name=Alice email=alice@example.org --dry-run
auto update apps wiki status=deprecated
auto link applications wiki people alice contribution_type=maintainer
auto delete stacks old-stack
auto images --fixable                  # images with a fixable vulnerability (system and app)
auto vuln CVE-2026-115560              # which apps and services have it
auto api GET /infra/loads              # any endpoint without its own command
```

`auto --help` lists all commands.

## 4. Claude Code: install the plugin

The repository is a Claude Code plugin marketplace with one plugin, `auto`.
It contains everything Claude Code needs:

- the **MCP server** (`auto mcp`, started from your installed `auto`
  binary), with the tools listed in section 5;
- the `auto:auto` skill: when to consult auto (questions about servers, apps,
  domains, proxies, ownership, uptime) and which tool answers what;
- the `auto:audit` skill: checks the record of the application or service in
  the current repo (see section 4b);
- the `auto:setup` skill: Claude checks what is missing (binary, sign-in,
  token, MCP connection, deploy repos for admins) and does steps 1 and 2 with
  the user, see "Setup with Claude" below;
- two hooks that make Claude suggest auto updates by itself (section 4b).

Claude asks before any write. You do not add the MCP server yourself: if you
added it by hand before (`claude mcp add auto ...`), remove that entry with
`claude mcp remove auto -s user`, or every tool shows up twice.

One user:

```
/plugin marketplace add GhentCDH/auto
/plugin install auto@auto
```

### Whole organization

Put this in the organization's Claude Code
[managed settings](https://code.claude.com/docs/en/managed-settings.md):

```json
{
  "extraKnownMarketplaces": {
    "auto": {
      "source": { "source": "github", "repo": "GhentCDH/auto" },
      "autoUpdate": true
    }
  },
  "enabledPlugins": {
    "auto@auto": true
  },
  "permissions": {
    "allow": [
      "mcp__plugin_auto_auto__auto_list",
      "mcp__plugin_auto_auto__auto_get",
      "mcp__plugin_auto_auto__auto_search",
      "mcp__plugin_auto_auto__auto_status",
      "mcp__plugin_auto_auto__auto_images",
      "mcp__plugin_auto_auto__auto_vulnerability",
      "mcp__plugin_auto_auto__auto_schema",
      "mcp__plugin_auto_auto__auto_overview",
      "mcp__plugin_auto_auto__auto_here",
      "mcp__plugin_auto_auto__auto_deploy_repos"
    ]
  }
}
```

The `permissions` part lets the read-only tools run without a prompt. Tools
that change data (`auto_create`, `auto_update`, `auto_delete`, `auto_link`,
`auto_unlink`, `auto_sync`) and the ones that reach out to live systems
(`auto_dns`, `auto_run_healthcheck`) still ask each time.

Claude Code registers the marketplace and installs the plugin at the start
of each user's next session. `autoUpdate` keeps it current: updates for a git
marketplace are off unless the managed entry turns them on. The repository is
public, so users need no git credentials.

There are two ways to deliver the settings. Use only one, because by default
only one managed source applies per machine, and server-managed settings win:

- **claude.ai admin console** (Team or Enterprise plan, Owner role):
  Organization settings > Claude Code > Managed settings
  (`https://claude.ai/admin-settings/claude-code`). It reaches everyone who
  signs in to Claude Code with an organization account. No change on machines.
- **A file on each machine**, for example through Puppet or MDM:
  - Linux: `/etc/claude-code/managed-settings.json`
  - macOS: `/Library/Application Support/ClaudeCode/managed-settings.json`
  - Windows: `C:\Program Files\ClaudeCode\managed-settings.json`

The claude.ai plugin library ("Sync from GitHub") is not an option for this
repository, because it only syncs from private or internal repositories.

The plugin has no `version`, so Claude Code follows the commit SHA. A skill
change reaches users after it is pushed to `main`, without a version bump.

Every user still needs the `auto` binary and a login with a saved token
(steps 1 and 2): the plugin starts `auto mcp`, and the hooks call `auto`.
Without the binary, `/mcp` shows the `auto` server as failed.

### Setup with Claude

Users do not have to follow steps 1 and 2 by hand. Ask Claude "set up auto",
or just ask a question about the infrastructure: on a machine where `auto`
is missing or not connected to a server, the session start hook tells
Claude so, and Claude offers the `auto:setup` skill. A tool error such as
`not signed in` leads there too. The skill:

1. checks the state with `auto --version`, `auto whoami` and the keys in the
   config file (it never prints the file, which holds the token);
2. installs the binary with the install script, after asking;
3. asks the user to run `! auto login --url https://auto.ghentcdh.be`
   (the browser login is the one step Claude cannot do), then creates and
   saves a token with its output discarded, so the secret stays out of the
   conversation;
4. has the user reconnect the MCP server (`/mcp`) and tests it;
5. for admins, sets up `deploy_repos` (see section 4b): asks for the
   checkout paths or offers to clone them;
6. offers to allow the read-only tools without prompts, when managed
   settings do not already do that.

Claude asks before it installs, clones or changes a file.

## 4b. Keeping an app's record up to date

Work on an application or service happens in its own repository. The plugin
connects that repository to its record in auto:

- `auto here` finds the record of the current git repository: first by
  `repository_url` (certain), then by name (a guess that Claude confirms with
  you). Filling in `repository_url` in auto makes the match exact.
- **Session start hook:** in a repo that matches, Claude is told which auto
  record it is, and that it should offer an update when the work changes how
  the app is deployed or reached. In other repos the hook stays silent.
- **Edit hook:** when Claude edits a deploy-related file (nomad jobs,
  compose files, Dockerfiles, Caddyfile, CI workflows, Terraform, ...), it is
  reminded once per session to tell you which part of the record may need an
  update.

The hooks follow your role in auto:

| Role | Session start | Edit hook | `deploy_repos` hint |
|---|---|---|---|
| admin (or a server without auth) | record + keep it in sync | yes | yes |
| editor | record + keep it in sync | no | no |
| viewer | record, read-only: no change proposals | no | no |
- **`auto:audit` skill** ("check if auto is up to date for this app"):
  compares the repo, the central deploy repos and the live systems with
  auto, area by area: fields, domains, infra, services, healthchecks and their
  Uptime Kuma sync, stack, maintainers and notes. You get a table of gaps
  with the exact commands, and nothing changes until you confirm.

The hooks call `auto` with a 4-second limit and cache the lookup for 6 hours
per repo (in `~/.cache/auto`). Without the binary, outside git repos, or when
the server cannot be reached, they do nothing.

Deployment details often live in central repos and not in the app's repo:
the Caddy proxy config (`caddy-config`) and the Nomad jobs
(`git@github.ugent.be:containers/nomad-jobs-ns-ghentcdh.git`). Everyone who
works with Claude on apps should have checkouts of both and list them in
`~/.config/auto/config.toml`:

```toml
deploy_repos = [
  "~/Projects/admin/caddy-config",
  "~/Projects/admin/nomad-jobs-ns-ghentcdh",
]
```

For admins without a `deploy_repos` key, the session start hook (in a repo
that matches a record) has Claude explain it once per session and offer to
add the paths. If you do not have these checkouts, set `deploy_repos = []`
and you are not asked again. Without checkouts, Claude answers deploy and
proxy questions from auto alone.
`auto deploy-repos --fetch` shows what each one holds and whether it is
behind its remote. Claude reads the remote version (`origin/<branch>`), so an
old checkout does not give an old answer, and it never pulls unless you ask.
With these repos, questions like "how is this app proxied?" are answered from
the real Caddy and Nomad config, not only from auto.

## 5. Claude Desktop and other MCP clients

Claude Code gets the MCP server from the plugin (section 4). Other clients
need it added by hand: add `auto mcp` as a stdio server. Use the full path to the binary, because
desktop apps often do not see your shell `PATH`. With a token saved by
`auto token create ... --save`, no secret goes into the client config.

Claude Desktop (`claude_desktop_config.json`):

```json
{
  "mcpServers": {
    "auto": {
      "command": "/home/you/.local/bin/auto",
      "args": ["mcp"]
    }
  }
}
```

Other clients (Codex, Cursor, opencode, ...) take the same command and
arguments in their own MCP config format. To point a client at another server
or account, set `AUTO_URL` and `AUTO_TOKEN` in the server's `env`.

The MCP server has 18 tools: `auto_list`, `auto_get`, `auto_search`,
`auto_status`, `auto_images`, `auto_vulnerability`, `auto_schema`,
`auto_overview`, `auto_here`, `auto_deploy_repos`, `auto_create`,
`auto_update`, `auto_delete`, `auto_link`, `auto_unlink`, `auto_dns`,
`auto_run_healthcheck` and `auto_sync`.
Reads are marked read-only and deletes as destructive, so clients can ask
before a write. Every write tool takes `dry_run`.

The skills come with the Claude Code plugin (step 4). Do not also upload them
as organization skills on claude.ai: the Desktop Code tab loads both, so
users would get them twice. The MCP server's own instructions already tell
the model when and how to use the tools.

The claude.ai web app cannot start local stdio servers. It would need a
remote MCP endpoint on the auto server, which does not exist yet.

## How it stays in sync with the server

The CLI does not hard-code fields. It reads create and update fields, list
filters and link relations from the server's `/api/openapi.json`, and allowed
values and defaults from `/api/config`, each time it runs. A new field in the
backend shows up in `auto schema`, in `key=value` parsing and in the MCP
server, without a new CLI release. Only a new entity kind needs a CLI change
(see "Adding a New Entity" in `AGENTS.md`).
