<div align="center">
  <img src="./public/app-icon.svg" alt="FlareGuard" width="84" height="84" />
  <h1>FlareGuard</h1>
  <p>A local-first desktop app for auditing security, monitoring usage, and inspecting resources across multiple Cloudflare accounts.</p>
  <p>
    <a href="#quick-start"><img src="https://img.shields.io/badge/Tauri-v2-24C8DB?style=flat-square&logo=tauri&logoColor=white" alt="Tauri v2" /></a>
    <a href="#tech-stack"><img src="https://img.shields.io/badge/Rust-Core-000000?style=flat-square&logo=rust&logoColor=white" alt="Rust" /></a>
    <a href="#tech-stack"><img src="https://img.shields.io/badge/React-19-61DAFB?style=flat-square&logo=react&logoColor=black" alt="React 19" /></a>
    <a href="./LICENSE"><img src="https://img.shields.io/badge/License-MIT-22C55E?style=flat-square" alt="MIT License" /></a>
  </p>
</div>

---

## Overview

FlareGuard connects directly to the Cloudflare API from your machine, groups Workers, Pages, D1 databases, R2 buckets, KV namespaces, AI Gateways, and Zones into logical apps, and runs 27 built-in security, runtime, AI gateway, cost, and config-drift checks.

Everything runs locally. API tokens are stored in your OS Keychain and never leave your machine.

## Screenshots

| Action Inbox | Apps |
| :---: | :---: |
| ![Action Inbox](./assets/screenshots/inbox.png) | ![Apps](./assets/screenshots/apps.png) |

| Topology Map | Read-Only D1 Studio |
| :---: | :---: |
| ![Topology Map](./assets/screenshots/topology.png) | ![Read-Only D1 Studio](./assets/screenshots/db-studio.png) |

| Read-Only R2 Media Studio |
| :---: |
| ![Read-Only R2 Media Studio](./assets/screenshots/media-studio.png) |

## Features

- **Multi-Account Auditing:** Connect multiple Cloudflare API tokens and inspect all accessible accounts in one view.
- **27 Built-In Rules:** Checks for exposed `*.workers.dev` routes, weak SSL/TLS modes, disabled HSTS/DNSSEC, expiring SSL certificates, public R2 buckets, plaintext secret variables, unproxied IPs, expiring tokens, WAF/rate-limit gaps, dangling CNAMEs, Pages/Access hygiene, AI Gateway auth/rate-limit/caching guardrails, Worker 5xx spikes, D1 read spikes, failing Cron triggers, Queue backlogs, KV errors, endpoint uptime, 24h audit log anomalies, 30-day cost forecasts, and local `wrangler.toml`/`wrangler.jsonc` drift.
- **Triage & Remediation:** Snooze or ignore findings with a reason, export Markdown/JSON reports, customize rule thresholds/severities via JSON Policy Packs, and optionally apply 1-click dry-run fixes for 7 security rules.
- **AI Gateway Observability:** View AI Gateways across accounts, guardrail status (auth, rate limiting, cache TTL), provider spend and cache savings breakdown, and a filterable LLM request log inspector.
- **Read-Only D1, R2 & KV Studios:** Browse D1 tables/schemas and run guarded read-only SQL; browse R2 buckets by folder with storage breakdown, inline image/JSON/CSV previews, and local download; browse KV namespaces by prefix with TTL countdowns and pretty-printed JSON values.
- **Live Operations:** Stream real-time Worker `trace-v1` WebSocket logs, inspect deployment history with rollback, view a 4-lane resource topology graph, snapshot DNS records with BIND export, and monitor custom domain uptime locally.
- **Cost & Activity:** Detects Workers Free vs. Paid plans, projects monthly usage/overages, and displays 7-day Cloudflare Audit Log diffs.
- **Desktop Integration:** `⌘K` quick command palette, menu bar tray, OS notifications, launch at login, and optional alert webhooks (Discord, Slack, Telegram, MS Teams, ntfy, Generic JSON).

## Security Model

```text
React WebView (UI)
  │  Tauri IPC (typed commands only — never receives raw tokens)
  ▼
Rust Core (src-tauri/)
  ├── OS Keychain (keyring)   — API tokens & webhook URLs
  ├── SQLite (rusqlite)       — local inventory, findings, triage, snapshots
  ├── Read-Only SQL Guard     — blocks mutating SQL and multi-statements
  └── Cloudflare API (TLS)    — direct requests to api.cloudflare.com
```

- No backend server and no telemetry.
- Works with read-only Cloudflare API tokens by default. Write permissions are only needed if you opt into 1-click remediation or Worker rollbacks.

## Quick Start

### Prerequisites

- [Bun](https://bun.sh/) `>= 1.1`
- [Rust & Cargo](https://rustup.rs/) `>= 1.80`
- **macOS:** Xcode Command Line Tools (`xcode-select --install`)
- **Windows:** Visual Studio C++ Build Tools and WebView2 (pre-installed on Windows 10/11)
- **Linux (Debian/Ubuntu):** `libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `libssl-dev`, `libsecret-1-dev`, and a running Secret Service daemon (`gnome-keyring` or `kwallet`)

### Development

```bash
git clone https://github.com/ycedrick/flareguard.git
cd flareguard

bun install
bun run tauri dev
```

### Demo Mode

You can try the app without connecting a Cloudflare token:

1. Open **Accounts** in the sidebar.
2. Click **Enable Demo Mode**.

Your real Keychain tokens (if any) are not modified when toggling Demo Mode.

### Build Desktop App

```bash
bun run tauri build
```

Installers are generated in `src-tauri/target/release/bundle/` (`.app`/`.dmg` on macOS, `.msi`/`.exe` on Windows, `.deb`/`.AppImage` on Linux). Pushing a version tag (e.g. `v0.1.0`) triggers the GitHub Actions release workflow to build all platforms automatically.

### Tests & Type Checking

```bash
# Rust tests
cd src-tauri && cargo test

# Frontend typecheck & build
npx tsc --noEmit && bun run build
```

## Cloudflare API Token Permissions

Recommended read-only token scopes:

- **Account:** `Workers Scripts: Read`, `Workers R2 Storage: Read`, `D1: Read`, `Workers KV Storage: Read`, `Cloudflare Pages: Read`, `Account Analytics: Read`, `Audit Logs: Read`, `Billing: Read`
- **Zone:** `Zone: Read`, `Zone Settings: Read`, `DNS: Read`, `Firewall Services: Read`

Optional write scopes (`Zone Settings: Edit`, `Workers Scripts: Edit`) are only required if you opt into 1-click remediation or Worker rollbacks.

## Tech Stack

- **Desktop & Backend:** Tauri v2, Rust, `tokio`, `reqwest`, `tokio-tungstenite`, `rusqlite`, `keyring`
- **Frontend:** React 19, TypeScript, Vite, Tailwind CSS v4, Lucide Icons

## Contributing

1. Fork the repo and create a branch.
2. Make your changes and add tests where appropriate.
3. Verify with `cd src-tauri && cargo test` and `npx tsc --noEmit && bun run build`.
4. Open a pull request.

## License

[MIT](./LICENSE)
