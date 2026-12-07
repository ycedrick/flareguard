# Agent & Contributor Guidelines: FlareGuard

## Repository Map

- `assets/screenshots/` — README screenshots (captured in Demo Mode).
- `src/` — React 19 + TypeScript + Tailwind CSS v4 frontend (UI only; never holds raw Cloudflare tokens).
- `src-tauri/` — Tauri v2 Rust backend:
  - `src/keychain.rs` — OS Keychain secret storage (`keyring`).
  - `src/db/` — Local SQLite database and versioned migrations (`rusqlite`).
  - `src/cloudflare/` — Cloudflare REST + GraphQL API client and Demo Mode mock provider.
  - `src/discovery.rs` — App Grouping Engine (correlates Workers, D1, R2, and Zones).
  - `src/rules/` — Pure deterministic security & runtime audit rules.
  - `src/scanner.rs` — Scan orchestration, finding diffing, and OS notifications.
  - `src/poller.rs` — Background polling loop.
  - `src/commands.rs` — Typed Tauri IPC commands.

## Architectural Rules

1. **Zero-Trust IPC Boundary:** Raw Cloudflare API tokens MUST NEVER cross IPC into the React frontend or be written to SQLite/logs. Only token metadata (`id`, `label`, `status`, `expires_at`) is stored in SQLite and returned to the UI.
2. **Deterministic Findings:** Every audit rule must produce a deterministic `fingerprint` (SHA-256 of `rule_id + account_id + resource_id`) so Snooze/Ignore triage survives across rescans.
3. **Rule Tests:** Whenever a new audit rule is added in `src-tauri/src/rules/`, register it in `rule_catalog()` and add both positive and negative unit tests.

## Verification Commands

Before finishing any changes, run:

```bash
# Rust backend tests & compile check
cd src-tauri && cargo test && cargo check

# Frontend typecheck & production build
npx tsc --noEmit && bun run build
```
