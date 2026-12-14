//  _____                                                                  _____
// ( ___ )                                                                ( ___ )
//  |   |~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~|   |
//  |   |      ***** *     **                                              |   |
//  |   |   ******  **    **** *                                           |   |
//  |   |  **   *  * **    ****                                            |   |
//  |   | *    *  *  **    * *                                             |   |
//  |   |     *  *    **   *           ***    ***  **   ****       ****    |   |
//  |   |    ** **    **   *    ***   * ***  **** * **    ***  *  * **** * |   |
//  |   |    ** **     **  *   * ***     *** *****  **     ****  **  ****  |   |
//  |   |    ** **     **  *  *   ***     ***  **   **      **  ****       |   |
//  |   |    ** **      ** * **    ***     ***      **      **    ***      |   |
//  |   |    ** **      ** * ********     * ***     **      **      ***    |   |
//  |   |    *  **       *** *******     *   ***    **      **        ***  |   |
//  |   |       *        *** **         *     ***   **      **   ****  **  |   |
//  |   |   ****          ** ****    * *       *** * ******* ** * **** *   |   |
//  |   |  *  *****           ******* *         ***   *****   **   ****    |   |
//  |   | *     **             *****                                       |   |
//  |   | *                                                                |   |
//  |   |  **                                                              |   |
//  |___|~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~|___|
// (_____)                                                                (_____)
//                                 Put your AIs in the same room

//! The desktop app: the hub plus a window, a tray icon and a global shortcut.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod update;

use nexus_core::engine::{Control, Event};
use nexus_core::settings::General;
use nexus_core::store::Store;
use nexus_hub::Hub;
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt as _};
use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut, ShortcutState};
use tauri_plugin_notification::NotificationExt as _;

const WINDOW: &str = "main";

struct App {
    /// `None` when another process is running the hub.
    hub: Option<Arc<Hub>>,
    /// The signed-in address of the interface.
    url: tauri::Url,
}

impl App {
    fn general(&self) -> General {
        self.hub
            .as_ref()
            .map(|hub| hub.with(|n| n.settings().general.clone()))
            .unwrap_or_default()
    }
}

/// The window is only kept while it is open: closing it frees the web view, so
/// Nexus costs a few megabytes in the tray. `first` plays the start-up animation.
fn build_window(app: &AppHandle, first: bool) -> tauri::Result<()> {
    let mut url = app.state::<App>().url.clone();
    if first {
        url.query_pairs_mut().append_pair("intro", "1");
    }
    let origin = url.origin();
    let window = WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::External(url))
        .title("Nexus")
        .inner_size(1280.0, 820.0)
        .min_inner_size(560.0, 480.0)
        // Matches the page, so the window never flashes white while loading.
        .background_color(tauri::window::Color(10, 10, 11, 255))
        // The page handles dropped files itself.
        .disable_drag_drop_handler()
        // The window only ever shows Nexus. Other links open in the browser.
        .on_navigation(move |next| next.origin() == origin)
        .on_new_window(|url, _| {
            if matches!(url.scheme(), "http" | "https") {
                let _ = tauri_plugin_opener::open_url(url.as_str(), None::<&str>);
            }
            NewWindowResponse::Deny
        });
    // macOS keeps its own three buttons, laid over the interface's title bar.
    // Elsewhere the interface draws them.
    #[cfg(target_os = "macos")]
    let window = window
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true)
        // Centres them in the interface's taller bar.
        .traffic_light_position(tauri::LogicalPosition::new(14.0, 20.0));
    #[cfg(not(target_os = "macos"))]
    let window = window.decorations(false);
    window.build()?;
    Ok(())
}

fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(WINDOW) {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
        return;
    }
    // Building a window inside an event handler deadlocks on Windows.
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(error) = build_window(&app, false) {
            tracing::warn!(%error, "could not open the window");
        }
        // Coming back from the tray is opening Nexus again.
        if let Some(hub) = &app.state::<App>().hub {
            update::check(&app, hub, update::Why::Opened);
        }
    });
}

fn toggle(app: &AppHandle) {
    match app.get_webview_window(WINDOW) {
        Some(window) if window.is_focused().unwrap_or(false) => {
            let _ = window.destroy();
        }
        _ => show(app),
    }
}

/// Makes "Start at login" match the setting.
fn apply_autostart(app: &AppHandle, wanted: bool) {
    let auto = app.autolaunch();
    if auto.is_enabled().unwrap_or(false) == wanted {
        return;
    }
    let result = if wanted {
        auto.enable()
    } else {
        auto.disable()
    };
    if let Err(error) = result {
        tracing::warn!(%error, "could not change the startup setting");
    }
}

/// Shows notifications and follows settings changes.
fn watch(app: AppHandle, hub: Arc<Hub>) {
    let mut events = hub.subscribe();
    tauri::async_runtime::spawn(async move {
        loop {
            match events.recv().await {
                Ok(Event::Notify { body, .. }) => {
                    let focused = app
                        .get_webview_window(WINDOW)
                        .and_then(|w| w.is_focused().ok())
                        .unwrap_or(false);
                    if !focused {
                        let _ = app
                            .notification()
                            .builder()
                            .title("Nexus")
                            .body(body)
                            .show();
                    }
                }
                Ok(Event::Settings) => {
                    apply_autostart(&app, hub.with(|n| n.settings().general.autostart));
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                _ => {}
            }
        }
    });
}

fn stop_everything(hub: &Hub) {
    hub.with(|n| {
        let ids: Vec<String> = n
            .rooms()
            .filter(|r| !r.turn.stopped)
            .map(|r| r.id.clone())
            .collect();
        for id in ids {
            if let Err(error) = n.control(&id, Control::Stop) {
                tracing::warn!(%error, "could not stop a chat");
            }
        }
    });
}

fn tray(app: &tauri::App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Nexus", true, None::<&str>)?;
    let stop = MenuItem::with_id(app, "stop", "Stop all AIs", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let newer = MenuItem::with_id(app, "update", "Check for updates", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &stop, &quit])?;
    if update::ENABLED {
        menu.insert(&newer, 2)?;
    }
    let mut builder = TrayIconBuilder::new()
        .tooltip("Nexus")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show(app),
            "stop" => {
                if let Some(hub) = &app.state::<App>().hub {
                    stop_everything(hub);
                }
            }
            "update" => {
                show(app);
                if let Some(hub) = &app.state::<App>().hub {
                    update::check(app, hub, update::Why::Asked);
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

/// Starts the hub, or joins one already running from the command line.
fn connect() -> anyhow::Result<(Option<Arc<Hub>>, String)> {
    let root = Store::default_root();
    match tauri::async_runtime::block_on(nexus_hub::start(root.clone(), None)) {
        Ok(running) => {
            let url = running.ui_url();
            Ok((Some(running.hub), url))
        }
        Err(error) => {
            tracing::warn!(%error, "using the hub that is already running");
            let port = Store::open(&root)?.settings()?.network.port;
            let key = nexus_hub::ui_key(&root)?;
            Ok((None, format!("http://127.0.0.1:{port}/?key={key}")))
        }
    }
}

fn setup(app: &mut tauri::App) -> anyhow::Result<()> {
    let (hub, url) = connect()?;
    let state = App {
        hub: hub.clone(),
        url: url.parse()?,
    };
    let general = state.general();
    app.manage(state);

    tray(app)?;
    if let Some(hub) = hub {
        apply_autostart(app.handle(), general.autostart);
        watch(app.handle().clone(), hub.clone());
        update::listen(app.handle(), &hub);
        update::check(app.handle(), &hub, update::Why::Opened);
    }
    let hidden = general.start_in_tray || std::env::args().any(|a| a == "--hidden");
    if !hidden {
        build_window(app.handle(), true)?;
    }
    Ok(())
}

fn run() -> anyhow::Result<()> {
    let shortcut = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyN);
    let shortcuts = tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, _, event| {
            if event.state() == ShortcutState::Pressed {
                toggle(app);
            }
        })
        .build();

    tauri::Builder::default()
        // Must come first, so a second launch just shows the window.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(shortcuts)
        .setup(move |app| {
            setup(app)?;
            use tauri_plugin_global_shortcut::GlobalShortcutExt as _;
            if let Err(error) = app.global_shortcut().register(shortcut) {
                tracing::warn!(%error, "the show/hide shortcut is taken by another app");
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { .. } = event {
                if !window.state::<App>().general().close_to_tray {
                    window.app_handle().exit(0);
                }
            }
        })
        .build(tauri::generate_context!())?
        .run(|app, event| match event {
            // Closing the last window leaves the tray running. Quit passes a code.
            RunEvent::ExitRequested {
                code: None, api, ..
            } => api.prevent_exit(),
            // A click on the Dock icon.
            #[cfg(target_os = "macos")]
            RunEvent::Reopen { .. } => show(app),
            _ => {
                let _ = app;
            }
        });
    Ok(())
}

fn main() -> anyhow::Result<()> {
    // Claude Desktop starts this same program as its MCP connection.
    if std::env::args().nth(1).as_deref() == Some("bridge") {
        return tokio::runtime::Runtime::new()?.block_on(nexus_hub::bridge::run());
    }
    run()
}
