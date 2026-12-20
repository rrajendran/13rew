/// Every command callable from the frontend. Commands not listed here cannot
/// be invoked at all; listed ones must also be granted in `capabilities/`.
const COMMANDS: &[&str] = &[
    "brew_execute",
    "brew_info",
    "brew_installed",
    "brew_outdated",
    "brew_search",
    "brew_package_info",
    "brew_install",
    "brew_uninstall",
    "brew_upgrade",
    "brew_update",
    "brew_untap",
    "brew_logs",
    "brew_leaves",
    "brew_services_list",
    "brew_services_action",
    "brew_deps_tree",
    "brew_deps_graph",
    "brewfile_export",
    "brewfile_import",
    "settings_get",
    "settings_set",
    "settings_get_all",
    "notification_send",
    "update_check",
    "update_install",
    "app_info",
    "menubar_enable",
    "menubar_disable",
    "open_external",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("failed to run tauri-build");
}
