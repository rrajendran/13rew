# Electron → Tauri API mapping

## IPC channels

All 25 `ipcMain.handle` channels from `src/main/preload.js` are ported 1:1. The renderer API
(`window.brewAPI`, `window.brewV2`) is unchanged; `src/renderer/js/tauri-bridge.js` maps it to commands.

| Electron channel | Tauri command | Rust |
|---|---|---|
| `brew:execute` | `brew_execute` | `services::brew::execute` — **allow-listed** subcommands/flags only |
| `brew:info` | `brew_info` | `services::brew::info` |
| `brew:installed` | `brew_installed` (`kind`) | `installed` |
| `brew:outdated` | `brew_outdated` | `outdated` |
| `brew:search` | `brew_search` | `search` (query validated) |
| `brew:package-info` | `brew_package_info` | `package_info` |
| `brew:install` | `brew_install` (`name`, `isCask`) | `install` |
| `brew:uninstall` | `brew_uninstall` | `uninstall` |
| `brew:upgrade` | `brew_upgrade` | `upgrade` (inactivity timeout, progress events) |
| `brew:update` | `brew_update` | `update` |
| `brew:logs` | `brew_logs` | store read |
| `brew:leaves` | `brew_leaves` | `leaves` |
| `brew:services:list` / `:action` | `brew_services_list` / `brew_services_action` | `services_*` |
| `brew:deps:tree` / `:graph` | `brew_deps_tree` / `brew_deps_graph` | `deps_*` |
| `brewfile:export` / `:import` | `brewfile_export` / `brewfile_import` | `services::brewfile` |
| `settings:get` / `:set` / `:getAll` | `settings_get` / `settings_set` / `settings_get_all` | `commands::settings` (key + value validation) |
| `notification:send` | `notification_send` | notification plugin (Rust side) |
| `update:check` / `update:install` | `update_check` / `update_install` | `services::updater` |
| `menubar:enable` / `:disable` | `menubar_enable` / `menubar_disable` | `platform::tray` |
| — | `app_info`, `open_external` (new) | version for About; https-only external links |

## Events (main → renderer)

Same names, now emitted with `app.emit`: `brew:progress`, `brew:upgrade:progress`,
`brew:upgrade:current`, `brew:outdated:list`, `update:checking|available|not-available|download-progress|downloaded|error`.
`update:available` now also carries `notes`, `date`, `currentVersion`.

## Error convention (preserved)

- brew commands **reject** with `{ success:false, output, error, code }` (`errors::BrewFailure`).
- services/deps/brewfile commands **resolve** with `{ success:false, error }`.
- Validation errors from `settings_*` reject with a string (bridge wraps it in an `Error` with `.error`).

## Electron API → Tauri

| Electron | Tauri equivalent used |
|---|---|
| `BrowserWindow` | `WebviewWindowBuilder::from_config` (`platform::window`); created on demand |
| `titleBarStyle: hiddenInset`, `trafficLightPosition` | `titleBarStyle: "Overlay"`, `trafficLightPosition` + `data-tauri-drag-region` |
| `ipcMain.handle` / `ipcRenderer.invoke` | `#[tauri::command]` / `invoke()` |
| `webContents.send` / `ipcRenderer.on` | `app.emit` / `event.listen` |
| `contextBridge` | `tauri-bridge.js` + app command ACL (`build.rs` + `capabilities/`) |
| `electron-store` | `services::store` (same `config.json`, same keys) |
| `child_process.spawn` | `tokio::process::Command` (no shell, `kill_on_drop`) |
| `Tray` / `Menu` | `tray-icon` feature (`platform::tray`) |
| `Notification` | `tauri-plugin-notification` (`platform::notify`) |
| `app.setLoginItemSettings` | `tauri-plugin-autostart` (LaunchAgent) |
| `app.dock.hide/show` | `ActivationPolicy::Accessory/Regular` |
| `electron-updater` | `tauri-plugin-updater` (GitHub Releases `latest.json`, signed) |
| `electron-log` | stderr / OS log (dev) |
| `window.open` (external) | `open_external` command (`tauri-plugin-opener`, http(s) only) |
| `dialog.showMessageBox` (updater) | In-app About card (`update-ui.js`) |
| `globalShortcut`, app menu, protocol handlers | Not used by the Electron app → not ported. The default macOS app menu (Edit/Window) is provided by Tauri. |
