//! Menu-bar (tray) integration — port of `src/main/menubar.js` (macOS).

use std::{sync::atomic::Ordering::Relaxed, time::Duration};

use serde_json::{Value, json};
use tauri::{
    AppHandle, Emitter, Manager, Wry,
    image::Image,
    menu::{CheckMenuItemBuilder, Menu, MenuBuilder, MenuItemBuilder},
    tray::TrayIconBuilder,
};
use tauri_plugin_autostart::ManagerExt;

use crate::{
    platform::{notify, window},
    services::brew,
    state::AppState,
};

pub const TRAY_ID: &str = "main";
const REFRESH_EVERY: Duration = Duration::from_secs(5 * 60);
const COUNT_TIMEOUT: Duration = Duration::from_secs(10);
const ICON: &[u8] = include_bytes!("../../icons/32x32.png");

fn busy_label(busy: bool, label: &str) -> String {
    if busy {
        format!("{label} …")
    } else {
        label.to_owned()
    }
}

fn build_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let st = app.state::<AppState>();
    let t = &st.tray;
    let (updating, upgrading, checking) = (
        t.updating.load(Relaxed),
        t.upgrading.load(Relaxed),
        t.checking_outdated.load(Relaxed),
    );
    let outdated = t.outdated.load(Relaxed);
    let background = st.store.get_bool("menubarOnly", false);
    let login = app.autolaunch().is_enabled().unwrap_or(false);

    MenuBuilder::new(app)
        .item(&MenuItemBuilder::with_id("open", "Open 13rew").build(app)?)
        .separator()
        .item(
            &MenuItemBuilder::with_id("update", busy_label(updating, "Brew Update"))
                .enabled(!updating)
                .build(app)?,
        )
        .item(
            &MenuItemBuilder::with_id("upgrade", busy_label(upgrading, "Upgrade All"))
                .enabled(!upgrading)
                .build(app)?,
        )
        .item(
            &MenuItemBuilder::with_id(
                "outdated",
                if checking {
                    busy_label(true, "Outdated")
                } else {
                    format!("Outdated ({outdated})")
                },
            )
            .enabled(!checking)
            .build(app)?,
        )
        .separator()
        .item(
            &CheckMenuItemBuilder::with_id("background", "Background Mode")
                .checked(background)
                .build(app)?,
        )
        .item(
            &CheckMenuItemBuilder::with_id("login", "Launch at Login")
                .checked(login)
                .build(app)?,
        )
        .separator()
        .item(&MenuItemBuilder::with_id("quit", "Quit").build(app)?)
        .build()
}

/// Re-render the menu and tooltip from current state.
pub fn rebuild(app: &AppHandle) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    if let Ok(menu) = build_menu(app) {
        let _ = tray.set_menu(Some(menu));
    }
    let t = &app.state::<AppState>().tray;
    let _ = tray.set_tooltip(Some(format!(
        "13rew — {} packages, {} outdated",
        t.total.load(Relaxed),
        t.outdated.load(Relaxed)
    )));
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    if app.tray_by_id(TRAY_ID).is_some() {
        return Ok(());
    }
    let menu = build_menu(app)?;
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(Image::from_bytes(ICON)?)
        .tooltip("13rew")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| on_menu_event(app, event.id().as_ref()))
        .build(app)?;
    let app = app.clone();
    tauri::async_runtime::spawn(async move { refresh(&app).await });
    Ok(())
}

pub fn destroy(app: &AppHandle) {
    let _ = app.remove_tray_by_id(TRAY_ID);
}

/// Refresh package counts (best effort, bounded by a timeout) and re-render.
pub async fn refresh(app: &AppHandle) {
    let st = app.state::<AppState>();
    let counts = tokio::time::timeout(COUNT_TIMEOUT, async {
        tokio::join!(
            brew::exec(&st, "list", &["--formula"], None),
            brew::exec(&st, "list", &["--cask"], None),
            brew::exec(&st, "outdated", &[], None),
        )
    })
    .await;
    if let Ok((f, c, o)) = counts {
        let n = |r: Result<crate::models::BrewOutput, _>| {
            r.map(|o| brew::lines(&o.output).len()).unwrap_or(0)
        };
        st.tray.total.store(n(f) + n(c), Relaxed);
        st.tray.outdated.store(n(o), Relaxed);
    }
    rebuild(app);
}

/// Periodic count refresh (every 5 minutes).
pub fn spawn_periodic(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut tick = tokio::time::interval(REFRESH_EVERY);
        tick.tick().await; // first tick fires immediately; `create` already refreshes
        loop {
            tick.tick().await;
            if app.tray_by_id(TRAY_ID).is_some() {
                refresh(&app).await;
            }
        }
    });
}

fn on_menu_event(app: &AppHandle, id: &str) {
    match id {
        "open" => window::show_main(app),
        "update" => spawn_update(app.clone()),
        "upgrade" => spawn_upgrade(app.clone()),
        "outdated" => spawn_outdated(app.clone()),
        "background" => set_background_mode(app, !is_background(app)),
        "login" => toggle_login(app),
        "quit" => app.exit(0),
        _ => {}
    }
}

fn is_background(app: &AppHandle) -> bool {
    app.state::<AppState>().store.get_bool("menubarOnly", false)
}

fn emitter(app: &AppHandle) -> impl Fn(&str, Value) + Send + Sync + '_ {
    move |event, payload| {
        let _ = app.emit(event, payload);
    }
}

fn reason(error: &str) -> String {
    if error.trim().is_empty() {
        "Unknown error".to_owned()
    } else {
        error.to_owned()
    }
}

fn spawn_update(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let st = app.state::<AppState>();
        if st.tray.updating.swap(true, Relaxed) {
            return;
        }
        rebuild(&app);
        match brew::update(&st, &emitter(&app)).await {
            Ok(_) => notify::send(
                &app,
                "Homebrew Update",
                "brew update completed successfully.",
            ),
            Err(e) => notify::send(&app, "Homebrew Update Failed", &reason(&e.error)),
        }
        st.tray.updating.store(false, Relaxed);
        refresh(&app).await;
    });
}

fn spawn_upgrade(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let st = app.state::<AppState>();
        if st.tray.upgrading.swap(true, Relaxed) {
            return;
        }
        rebuild(&app);
        match brew::upgrade(&st, None, &emitter(&app)).await {
            Ok(_) => notify::send(
                &app,
                "Homebrew Upgrade",
                "brew upgrade completed successfully.",
            ),
            Err(e) => notify::send(&app, "Homebrew Upgrade Failed", &reason(&e.error)),
        }
        st.tray.upgrading.store(false, Relaxed);
        refresh(&app).await;
    });
}

fn spawn_outdated(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let st = app.state::<AppState>();
        if st.tray.checking_outdated.swap(true, Relaxed) {
            return;
        }
        rebuild(&app);
        match brew::exec(&st, "outdated", &[], None).await {
            Ok(r) => {
                let count = brew::lines(&r.output).len();
                st.tray.outdated.store(count, Relaxed);
                notify::send(
                    &app,
                    "Outdated Packages",
                    &format!("{count} packages are outdated."),
                );
                let _ = app.emit("brew:outdated:list", json!(r.output));
            }
            Err(e) => notify::send(&app, "Outdated Check Failed", &reason(&e.error)),
        }
        st.tray.checking_outdated.store(false, Relaxed);
        rebuild(&app);
    });
}

/// Background mode = menu-bar only: no Dock icon, no window until requested.
pub fn set_background_mode(app: &AppHandle, enabled: bool) {
    app.state::<AppState>()
        .store
        .set("menubarOnly", json!(enabled));
    #[cfg(target_os = "macos")]
    {
        use tauri::ActivationPolicy;
        if enabled {
            let _ = app.set_activation_policy(ActivationPolicy::Accessory);
            if let Some(w) = app.get_webview_window(window::MAIN) {
                let _ = w.hide();
            }
        } else {
            let _ = app.set_activation_policy(ActivationPolicy::Regular);
            window::show_main(app);
        }
    }
    rebuild(app);
}

fn toggle_login(app: &AppHandle) {
    let auto = app.autolaunch();
    let result = if auto.is_enabled().unwrap_or(false) {
        auto.disable()
    } else {
        auto.enable()
    };
    if let Err(e) = result {
        eprintln!("[tray] launch-at-login toggle failed: {e}");
    }
    rebuild(app);
}
