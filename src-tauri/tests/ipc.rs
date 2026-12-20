//! IPC command tests: drive the real command handlers through Tauri's own
//! argument deserialisation (mock runtime) against a fake `brew` script. This
//! locks in the argument names the JS bridge sends (kind, isCask, opts, …) and
//! the Electron-compatible success/error shapes.

use std::{
    os::unix::fs::PermissionsExt,
    sync::{Mutex, mpsc},
};

use rew13_lib::{
    commands::{brew, settings},
    services::store::Store,
    state::AppState,
};
use serde_json::{Value, json};
use tauri::{
    Listener, WebviewWindow, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets},
    webview::InvokeRequest,
};

const FAKE_BREW: &str = r#"#!/bin/sh
case "$1" in
  --version) echo "Homebrew 4.5.0" ;;
  list)
    if [ "$2" = "--formula" ]; then printf 'wget\nnode\n'; else printf 'firefox\nnode\n'; fi ;;
  outdated)
    if [ "$2" = "--json=v2" ]; then echo '{"formulae":[{"name":"wget","current_version":"2"}],"casks":[]}'; fi ;;
  install|uninstall|link) echo "ran: $*" ;;
  upgrade) echo "==> Upgrading wget 1 -> 2"; echo "done" ;;
  update) echo "Updated 1 tap" ;;
  services) printf 'Name Status User File\nredis started bob /x/redis.plist\n' ;;
  *) echo "unhandled: $*" >&2; exit 1 ;;
esac
"#;

struct Harness {
    app: tauri::App<MockRuntime>,
    window: WebviewWindow<MockRuntime>,
    _dir: tempfile::TempDir,
}

fn harness() -> Harness {
    let dir = tempfile::tempdir().unwrap();
    let brew_path = dir.path().join("brew");
    std::fs::write(&brew_path, FAKE_BREW).unwrap();
    std::fs::set_permissions(&brew_path, std::fs::Permissions::from_mode(0o755)).unwrap();
    let config = dir.path().join("config.json");
    std::fs::write(
        &config,
        json!({ "brewPath": brew_path, "theme": "overdrive" }).to_string(),
    )
    .unwrap();

    let app = mock_builder()
        .manage(AppState::new(Store::open(&config)))
        .invoke_handler(tauri::generate_handler![
            brew::brew_execute,
            brew::brew_info,
            brew::brew_installed,
            brew::brew_outdated,
            brew::brew_install,
            brew::brew_uninstall,
            brew::brew_upgrade,
            brew::brew_update,
            brew::brew_logs,
            brew::brew_services_list,
            brew::brew_services_action,
            brew::brewfile_import,
            settings::settings_get,
            settings::settings_set,
            settings::settings_get_all,
        ])
        .build(mock_context(noop_assets()))
        .unwrap();
    let window = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    Harness {
        app,
        window,
        _dir: dir,
    }
}

/// Invoke a command; `Ok` is the resolved value, `Err` the rejection payload.
fn invoke(h: &Harness, cmd: &str, args: Value) -> Result<Value, Value> {
    get_ipc_response(
        &h.window,
        InvokeRequest {
            cmd: cmd.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: "tauri://localhost".parse().unwrap(),
            body: InvokeBody::Json(args),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        },
    )
    .map(|body| body.deserialize::<Value>().unwrap())
}

#[test]
fn installed_uses_kind_argument_and_merges_types() {
    let h = harness();
    let cask = invoke(&h, "brew_installed", json!({ "kind": "cask" })).unwrap();
    assert_eq!(
        cask,
        json!([
            { "name": "firefox", "types": ["cask"], "type": "cask" },
            { "name": "node", "types": ["cask"], "type": "cask" },
        ])
    );
    // No `kind` (what the bridge sends for getInstalled()) means "all".
    let all = invoke(&h, "brew_installed", json!({})).unwrap();
    let node = all
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "node")
        .unwrap();
    assert_eq!(node["type"], "both");
    assert_eq!(all.as_array().unwrap().len(), 3);
}

#[test]
fn info_counts_packages() {
    let h = harness();
    let info = invoke(&h, "brew_info", json!({})).unwrap();
    assert_eq!(info["version"], "Homebrew 4.5.0");
    assert_eq!(info["formulaeCount"], 2);
    assert_eq!(info["casksCount"], 2);
    assert!(info["lastUpdate"].is_null());
}

#[test]
fn outdated_is_normalised() {
    let h = harness();
    let out = invoke(&h, "brew_outdated", json!({})).unwrap();
    assert_eq!(out[0]["name"], "wget");
    assert_eq!(out[0]["type"], "formula");
}

#[test]
fn install_with_iscask_runs_cask_install_and_logs() {
    let h = harness();
    let res = invoke(
        &h,
        "brew_install",
        json!({ "name": "firefox", "isCask": true }),
    )
    .unwrap();
    assert_eq!(res["success"], true);
    assert_eq!(res["output"], "ran: install --cask firefox\n");
    // isCask omitted (bridge passes undefined) means a plain formula install.
    let res = invoke(&h, "brew_install", json!({ "name": "wget" })).unwrap();
    assert_eq!(res["output"], "ran: install wget\n");

    let logs = invoke(&h, "brew_logs", json!({})).unwrap();
    assert_eq!(logs.as_array().unwrap().len(), 2);
    assert_eq!(logs[0]["target"], "wget"); // newest first
    assert_eq!(logs[0]["action"], "install");
    assert_eq!(logs[0]["success"], true);
}

#[test]
fn install_rejects_option_injection_with_electron_error_shape() {
    let h = harness();
    let err = invoke(&h, "brew_install", json!({ "name": "--cask" })).unwrap_err();
    assert_eq!(err["success"], false);
    assert!(
        err["error"]
            .as_str()
            .unwrap()
            .contains("Invalid package name")
    );
    assert_eq!(err["code"], -1);
    let err = invoke(&h, "brew_uninstall", json!({ "name": "a;rm -rf /" })).unwrap_err();
    assert_eq!(err["success"], false);
}

#[test]
fn failed_brew_command_rejects_with_output_error_and_code() {
    let h = harness();
    // The fake brew exits 1 for `uninstall`-adjacent unknown subcommands via execute->doctor.
    let err = invoke(
        &h,
        "brew_execute",
        json!({ "command": "doctor", "args": [] }),
    )
    .unwrap_err();
    assert_eq!(err["success"], false);
    assert_eq!(err["code"], 1);
    assert_eq!(err["error"], "unhandled: doctor\n");
}

#[test]
fn execute_enforces_the_allowlist() {
    let h = harness();
    let ok = invoke(
        &h,
        "brew_execute",
        json!({ "command": "link", "args": ["--overwrite", "node"] }),
    )
    .unwrap();
    assert_eq!(ok["output"], "ran: link --overwrite node\n");
    let err = invoke(
        &h,
        "brew_execute",
        json!({ "command": "install", "args": ["x"] }),
    )
    .unwrap_err();
    assert!(err["error"].as_str().unwrap().contains("not permitted"));
    let err = invoke(
        &h,
        "brew_execute",
        json!({ "command": "link", "args": ["$(touch /tmp/pwned)"] }),
    )
    .unwrap_err();
    assert!(err["error"].as_str().unwrap().contains("Invalid argument"));
}

#[test]
fn upgrade_emits_progress_and_current_package_events() {
    let h = harness();
    let (tx, rx) = mpsc::channel::<(String, String)>();
    let tx = Mutex::new(tx);
    for event in ["brew:upgrade:progress", "brew:upgrade:current"] {
        let tx = tx.lock().unwrap().clone();
        h.app.listen(event, move |e| {
            let _ = tx.send((event.to_owned(), e.payload().to_owned()));
        });
    }
    let res = invoke(&h, "brew_upgrade", json!({ "name": null })).unwrap();
    assert_eq!(res["success"], true);
    assert!(res["output"].as_str().unwrap().contains("Upgrading wget"));

    let events: Vec<_> = rx.try_iter().collect();
    assert!(
        events
            .iter()
            .any(|(e, p)| e == "brew:upgrade:progress" && p.contains("Upgrading wget"))
    );
    assert!(events.contains(&(
        "brew:upgrade:current".into(),
        r#"{"package":"wget"}"#.into()
    )));
    let logs = invoke(&h, "brew_logs", json!({})).unwrap();
    assert_eq!(logs[0]["target"], "all");
}

#[test]
fn update_sets_last_update_and_streams_progress() {
    let h = harness();
    let (tx, rx) = mpsc::channel::<String>();
    h.app.listen("brew:progress", move |e| {
        let _ = tx.send(e.payload().to_owned());
    });
    invoke(&h, "brew_update", json!({})).unwrap();
    assert!(rx.try_iter().any(|p| p.contains("Updated 1 tap")));
    let info = invoke(&h, "brew_info", json!({})).unwrap();
    assert!(info["lastUpdate"].as_str().unwrap().ends_with('Z'));
}

#[test]
fn services_and_brewfile() {
    let h = harness();
    let list = invoke(&h, "brew_services_list", json!({})).unwrap();
    assert_eq!(list[1]["name"], "redis");
    assert_eq!(list[1]["status"], "started");
    let bad = invoke(
        &h,
        "brew_services_action",
        json!({ "action": "explode", "name": "redis" }),
    )
    .unwrap();
    assert_eq!(bad, json!({ "success": false, "error": "Invalid action" }));

    let content = "brew \"wget\"\ncask \"firefox\"\n";
    // `opts` omitted -> dry run by default.
    let dry = invoke(&h, "brewfile_import", json!({ "content": content })).unwrap();
    assert_eq!(dry["toInstall"].as_array().unwrap().len(), 2);
    let real = invoke(
        &h,
        "brewfile_import",
        json!({ "content": content, "opts": { "dryRun": false } }),
    )
    .unwrap();
    assert_eq!(real["results"].as_array().unwrap().len(), 2);
    assert_eq!(real["results"][0]["success"], true);
}

#[test]
fn settings_roundtrip_defaults_and_guards() {
    let h = harness();
    let all = invoke(&h, "settings_get_all", json!({})).unwrap();
    assert_eq!(all["theme"], "overdrive"); // from the pre-existing config file
    assert_eq!(all["notifications"], true);
    assert_eq!(all["autoUpdate"], false); // brew auto-update: unchanged default
    assert_eq!(all["appUpdateCheck"], true);
    assert_eq!(all["safeMode"], true);
    assert_eq!(all["upgradeTimeoutMinutes"], 10);

    assert_eq!(
        invoke(
            &h,
            "settings_set",
            json!({ "key": "theme", "value": "steady-cruise" })
        )
        .unwrap(),
        json!(true)
    );
    assert_eq!(
        invoke(&h, "settings_get", json!({ "key": "theme" })).unwrap(),
        json!("steady-cruise")
    );
    assert_eq!(
        invoke(&h, "settings_get", json!({ "key": "nope" })).unwrap(),
        Value::Null
    );

    // Guards: arbitrary executables, app-managed keys, odd keys.
    let e = invoke(
        &h,
        "settings_set",
        json!({ "key": "brewPath", "value": "/bin/sh" }),
    )
    .unwrap_err();
    assert!(e.as_str().unwrap().contains("brewPath"));
    assert!(invoke(&h, "settings_set", json!({ "key": "logs", "value": [] })).is_err());
    assert!(invoke(&h, "settings_set", json!({ "key": "a.b", "value": 1 })).is_err());
    assert!(
        invoke(
            &h,
            "settings_set",
            json!({ "key": "x", "value": "a".repeat(70_000) })
        )
        .is_err()
    );
    // A valid brewPath is accepted.
    assert!(
        invoke(
            &h,
            "settings_set",
            json!({ "key": "brewPath", "value": "/opt/homebrew/bin/brew" })
        )
        .is_ok()
    );
}
