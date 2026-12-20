# Electron → Tauri migration assessment

Baseline taken from the `main` branch at v1.0.2 before any change.

## Application profile

| | |
|---|---|
| Name / id | `13rew` / `com.brewdesktop.app` (kept) |
| Stack | Plain JavaScript Electron 28 app — no framework, no bundler, no router |
| Size | ≈ 5,200 LOC: main process 1,826 · renderer JS 2,574 · HTML/CSS ≈ 820 |
| Native modules | None |
| Core job | Spawn the `brew` CLI and present results; menubar/tray; auto-update |
| Persistence | `electron-store` → `~/Library/Application Support/13rew/config.json` (flat JSON) |
| Tests | None (no framework, no CI tests) |
| Release | `electron-builder` + `electron-updater` (GitHub provider), manual workflow |

## 1. Reusable as-is
- All renderer code: `views.js`, `actions.js`, `app.js`, HTML, CSS, three themes.
- The renderer-facing API contract (`window.brewAPI`, `window.brewV2`) — preserved by a shim.
- Application identifier, `config.json` format and keys, brew path detection order.
- Icons/artwork.

## 2. Modified
- `index.html`: add bridge script, vendored d3, drag-region attribute, CSP.
- `views.js` Settings → About card (real version, update panel); asset paths moved inside the frontend root.
- `app.js`: update listeners delegated to `update-ui.js`.
- `actions.js`: removed dead `window.require('electron')` clipboard fallback.

## 3. Electron APIs replaced
`BrowserWindow`, `ipcMain`/`ipcRenderer`, `contextBridge`, `Tray`, `Menu`, `Notification`,
`app.dock`, `app.setLoginItemSettings`, `autoUpdater`, `dialog`, `shell.openPath`, `electron-log`.
Full table: [api-mapping.md](api-mapping.md).

## 4. Node.js dependencies replaced
| Node | Rust |
|---|---|
| `child_process.spawn/execSync` | `tokio::process`, `std::process` (`which brew`) |
| `fs.existsSync`, `path`, `os` | `std::fs`, `std::path`, Tauri path API |
| `electron-store` | `services::store` (serde_json, atomic write) |
| `electron-updater` | `tauri-plugin-updater` |
| `electron-log` | stderr |
| `vis-network` (declared, never used) | removed |

## 5. Features implemented in Rust
Brew process runner (streaming, inactivity kill), TTL/LRU cache, brew output parsers, Brewfile
export/import, action log, settings store, tray + menubar-only mode + launch-at-login, update service,
input validation / command allow-list.

## 6. Risks and how they were handled
| Risk | Handling |
|---|---|
| Existing user settings lost | Same `config.json` path/keys; test loads an Electron-format file; real file verified byte-identical after a launch |
| Electron installs can't auto-update to Tauri (different feed format + signing) | One-time bridge release (v1.0.3) — see RELEASING.md |
| `hiddenInset` title bar | `titleBarStyle: Overlay` + `trafficLightPosition` + `data-tauri-drag-region` (**needs visual check**) |
| Minimal PATH when launched from Finder | Absolute `brewPath`; child gets `/opt/homebrew/bin:/usr/local/bin:…` |
| Inline `onclick` handlers vs CSP | CSP keeps `'unsafe-inline'` for scripts (follow-up: remove inline handlers) |
| d3 loaded from a CDN (fails offline, conflicts with CSP) | Vendored `d3@7.9.0` |
| Frontend could run arbitrary executables/commands | No shell/fs plugin permissions; allow-listed commands; validated names; `brewPath` must be an absolute `…/brew` |
| Stale window handle in updater (menubar-only mode) | Window is looked up on every use (`platform::window`) |

## Pre-existing defects found (and fixed or noted)
- Second, dead tray implementation in `main.js` (pointed at a missing icon) — dropped; one tray.
- `menubar:disable` never actually worked; it now removes the tray (and exits background mode first so the app stays reachable).
- Cache was not invalidated after install/uninstall/upgrade/update (stale counts for up to 5 s) — now cleared.
- `gh:release` script pointed to a file that did not exist; the workflow used mismatched artifact actions — replaced.
- Package names/arguments reached `brew` unvalidated (option injection e.g. `--cask`) — now validated.
- `autoUpdate` setting is "auto-update **brew** on launch"; app-update checks use a separate `appUpdateCheck` key.
