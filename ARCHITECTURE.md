# 13rew — Architecture

13rew is a macOS GUI for Homebrew built with **Tauri 2**: a vanilla-JS frontend rendered by the system
WebKit view, and a **Rust** backend that runs `brew` and talks to the OS.

```
┌──────────────────────────── Webview (src/renderer) ────────────────────────────┐
│  index.html · views.js · actions.js · app.js · update-ui.js · themes (CSS)      │
│  window.brewAPI / window.brewV2   ← js/tauri-bridge.js (invoke + event.listen) │
└───────────────┬───────────────────────────────────────▲────────────────────────┘
        commands (invoke, ACL-checked)            events (emit)
┌───────────────▼───────────────────────────────────────┴────────────────────────┐
│ Rust backend (src-tauri/src)                                                    │
│  commands/   thin typed IPC layer: brew.rs · settings.rs · system.rs            │
│  services/   brew (runner, parsers, ops) · brewfile · cache · store ·           │
│              updater · validate                                                 │
│  platform/   tray (menubar) · window lifecycle · notifications                  │
│  models/ errors/ state.rs                                                       │
└───────────────┬─────────────────────────────────────────────────────────────────┘
                │ tokio::process (no shell)            │ JSON file
                ▼                                      ▼
            /opt/homebrew/bin/brew          ~/Library/Application Support/13rew/config.json
```

## Responsibilities

**Frontend** — UI rendering, view state (`window.state`), user interaction, presentation. It never
touches the OS directly; everything goes through `tauri-bridge.js`, which preserves the API the app
has always used (`brewAPI.install(name, isCask)`, `onUpgradeProgress(cb)`, …).

**Backend** — everything with side effects: running brew, settings and action log, tray/menubar,
notifications, launch-at-login, application updates.

## IPC

- **Commands** (`#[tauri::command]`, async, typed): see [docs/migration/api-mapping.md](docs/migration/api-mapping.md).
  Registered in `lib.rs` (`generate_handler!`), listed in `build.rs` (`COMMANDS`) and granted in
  `capabilities/default.json`. A test fails if the three lists disagree.
- **Events** (backend → UI): `brew:progress`, `brew:upgrade:progress`, `brew:upgrade:current`,
  `brew:outdated:list`, `update:*`.
- **Errors**: brew commands reject with `{success:false, output, error, code}` (`errors::BrewFailure`);
  service-style commands resolve with `{success:false, error}`.

## Security model

| Layer | Control |
|---|---|
| Permissions | App-command ACL; capability grants core events/dragging + the app's own commands only. No `fs`, `shell`, `http` or plugin permissions reach the UI |
| Process execution | `tokio::process::Command` with an argument vector — no shell, stdin closed, `kill_on_drop` |
| Input | `services/validate.rs`: package names (`[A-Za-z0-9@+._/-]`, no leading `-`, no `..`), search queries, allow-listed `brew_execute` subcommands/flags |
| Settings | Key charset/length, 64 KB value cap, `logs` app-managed, `brewPath` must be an absolute path ending in `/brew` |
| Web content | CSP: `default-src 'self'`, scripts/styles from the app only (`'unsafe-inline'` still needed for inline handlers — tracked follow-up), no remote hosts; d3 is vendored |
| External links | `open_external`: http(s) only |
| Updates | HTTPS endpoint, minisign signature verified against the embedded public key before install |

## State

- **Renderer**: `window.state` (view, settings snapshot, sidebar), update state in `update-ui.js`.
- **Persistent**: flat JSON `config.json` (settings, `logs` ≤ 100 entries, `lastUpdate`, …), written atomically
  (`services/store.rs`). Same file/keys as the former Electron build, so upgrades keep user data.
- **In-memory**: TTL/LRU cache of brew results (≤ 100 entries, per-call TTL, cleared after mutating
  operations), tray counters, pending (downloaded) update.

## Lifecycle (macOS)

- Closing the last window keeps the app running (menu-bar item stays); dock click re-opens the window.
- **Background Mode** (`menubarOnly`): `ActivationPolicy::Accessory` (no Dock icon), no window until
  *Open 13rew*; the window is created on demand and looked up fresh each time.
- Tray menu: Open, Brew Update, Upgrade All, Outdated (n), Background Mode, Launch at Login, Quit.
  Counts refresh every 5 minutes.
- Launch at login uses a LaunchAgent (autostart plugin).

## Updates

`tauri-plugin-updater` → `https://github.com/rrajendran/13rew/releases/latest/download/latest.json`.
Check 5 s after launch and every 6 h (setting `appUpdateCheck`); download with progress; verify; the user
chooses *Install & Restart*. Details and recovery: [docs/RELEASING.md](docs/RELEASING.md).

## Build & tests

- `npm run dev` / `npm run build` (Tauri CLI). Universal macOS app in CI; DMG + updater bundle + `latest.json` on release.
- `npm test`: JS (bridge, update UI, repo invariants, release verification) and Rust (unit tests,
  process runner against a fake `brew`, IPC command tests through Tauri's mock runtime).

## Extension points

Add a command: implement in `commands/`, register in `lib.rs` + `build.rs`, grant in the capability,
expose in `tauri-bridge.js`, add an IPC test in `src-tauri/tests/ipc.rs`.
