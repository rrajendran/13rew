//! Homebrew commands. Errors reject with the Electron-compatible
//! `{ success:false, output, error, code }` shape (see `BrewFailure`).

use serde_json::Value;
use tauri::{AppHandle, Runtime, State};

use super::emitter;
use crate::{
    errors::BrewFailure,
    models::{BrewOutput, ImportOptions},
    services::brew,
    state::AppState,
};

type Res<T> = Result<T, BrewFailure>;

#[tauri::command]
pub async fn brew_execute<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    command: String,
    args: Option<Vec<String>>,
) -> Res<BrewOutput> {
    brew::execute(&state, &command, &args.unwrap_or_default(), &emitter(&app)).await
}

#[tauri::command]
pub async fn brew_info(state: State<'_, AppState>) -> Res<Value> {
    brew::info(&state).await
}

#[tauri::command]
pub async fn brew_installed(state: State<'_, AppState>, kind: Option<String>) -> Res<Value> {
    brew::installed(&state, kind.as_deref().unwrap_or("all")).await
}

#[tauri::command]
pub async fn brew_outdated(state: State<'_, AppState>) -> Res<Vec<Value>> {
    Ok(brew::outdated(&state).await)
}

#[tauri::command]
pub async fn brew_search(state: State<'_, AppState>, query: String) -> Res<Vec<String>> {
    brew::search(&state, &query).await
}

#[tauri::command]
pub async fn brew_package_info(state: State<'_, AppState>, name: String) -> Res<Value> {
    brew::package_info(&state, &name).await
}

#[tauri::command]
pub async fn brew_install(
    state: State<'_, AppState>,
    name: String,
    is_cask: Option<bool>,
) -> Res<BrewOutput> {
    brew::install(&state, &name, is_cask.unwrap_or(false)).await
}

#[tauri::command]
pub async fn brew_uninstall(state: State<'_, AppState>, name: String) -> Res<BrewOutput> {
    brew::uninstall(&state, &name).await
}

#[tauri::command]
pub async fn brew_untap(state: State<'_, AppState>, name: String) -> Res<BrewOutput> {
    brew::untap(&state, &name).await
}

#[tauri::command]
pub async fn brew_upgrade<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    name: Option<String>,
) -> Res<BrewOutput> {
    brew::upgrade(&state, name.as_deref(), &emitter(&app)).await
}

#[tauri::command]
pub async fn brew_update<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> Res<BrewOutput> {
    brew::update(&state, &emitter(&app)).await
}

#[tauri::command]
pub async fn brew_logs(state: State<'_, AppState>) -> Res<Value> {
    Ok(state
        .store
        .get("logs")
        .filter(Value::is_array)
        .unwrap_or_else(|| Value::Array(vec![])))
}

#[tauri::command]
pub async fn brew_leaves(state: State<'_, AppState>) -> Res<Value> {
    Ok(brew::leaves(&state).await)
}

#[tauri::command]
pub async fn brew_services_list(state: State<'_, AppState>) -> Res<Vec<Value>> {
    Ok(brew::services_list(&state).await)
}

#[tauri::command]
pub async fn brew_services_action(
    state: State<'_, AppState>,
    action: String,
    name: String,
) -> Res<Value> {
    Ok(brew::services_action(&state, &action, &name).await)
}

#[tauri::command]
pub async fn brew_deps_tree(state: State<'_, AppState>, formula: String) -> Res<Value> {
    Ok(brew::deps_tree(&state, &formula).await)
}

#[tauri::command]
pub async fn brew_deps_graph(
    state: State<'_, AppState>,
    packages: Option<Vec<String>>,
) -> Res<Value> {
    Ok(brew::deps_graph(&state, &packages.unwrap_or_default()).await)
}

#[tauri::command]
pub async fn brewfile_export(state: State<'_, AppState>) -> Res<Value> {
    Ok(brew::brewfile_export(&state).await)
}

#[tauri::command]
pub async fn brewfile_import(
    state: State<'_, AppState>,
    content: Option<String>,
    opts: Option<ImportOptions>,
) -> Res<Value> {
    let dry_run = opts.and_then(|o| o.dry_run).unwrap_or(true);
    Ok(brew::brewfile_import(&state, &content.unwrap_or_default(), dry_run).await)
}
