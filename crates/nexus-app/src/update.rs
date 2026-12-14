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

//! Keeps the app current. New versions come from the project's GitHub releases
//! and are only installed if they carry the project's signature. The macOS and
//! Linux betas are not signed for updates, so only Windows looks for them.

use nexus_hub::{Hub, Update};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::AppHandle;
use tauri_plugin_updater::{Updater, UpdaterExt as _};

/// How long a check may take before it is given up, so being offline costs nothing.
const PATIENCE: Duration = Duration::from_secs(15);

pub const ENABLED: bool = cfg!(windows);

/// Set while a check is running, so two openings never install twice.
static BUSY: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// Nexus was opened. Install if nothing would be interrupted.
    Opened,
    /// The person asked for it.
    Asked,
}

/// Looks for a new version in the background.
pub fn check(app: &AppHandle, hub: &Arc<Hub>, why: Why) {
    if !ENABLED || why == Why::Opened && !hub.with(|n| n.settings().general.auto_update) {
        return;
    }
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    let (app, hub) = (app.clone(), hub.clone());
    tauri::async_runtime::spawn(async move {
        if let Err(error) = run(&app, &hub, why).await {
            tracing::warn!(%error, "could not update");
            hub.set_update(Update::Failed);
        }
        BUSY.store(false, Ordering::SeqCst);
    });
}

/// Installs when the person presses the button in the window.
pub fn listen(app: &AppHandle, hub: &Arc<Hub>) {
    let Some(mut requests) = hub.update_requests() else {
        return;
    };
    let (app, hub) = (app.clone(), hub.clone());
    tauri::async_runtime::spawn(async move {
        while requests.recv().await.is_some() {
            check(&app, &hub, Why::Asked);
        }
    });
}

fn updater(app: &AppHandle) -> tauri_plugin_updater::Result<Updater> {
    let builder = app.updater_builder().timeout(PATIENCE);
    // Lets a development build be pointed at a local test feed.
    #[cfg(debug_assertions)]
    let builder = match std::env::var("NEXUS_UPDATE_URL")
        .ok()
        .and_then(|url| url.parse().ok())
    {
        Some(url) => builder.endpoints(vec![url])?,
        None => builder,
    };
    builder.build()
}

/// The version last handed to the installer. Finding it offered again means the
/// install did not take, and retrying on every start would trap the person.
fn marker(hub: &Hub) -> PathBuf {
    hub.root().join("update-attempt")
}

async fn run(app: &AppHandle, hub: &Arc<Hub>, why: Why) -> tauri_plugin_updater::Result<()> {
    hub.set_update(Update::Checking);
    let Some(update) = updater(app)?.check().await? else {
        hub.set_update(Update::Current);
        return Ok(());
    };
    let version = update.version.clone();
    let tried = std::fs::read_to_string(marker(hub)).is_ok_and(|v| v == version);
    if why == Why::Opened && (tried || hub.busy()) {
        hub.set_update(Update::Available { version });
        return Ok(());
    }
    hub.set_update(Update::Installing {
        version: version.clone(),
        percent: 0,
    });
    let mut received = 0u64;
    let bytes = update
        .download(
            |chunk, total| {
                received += chunk as u64;
                if let Some(total) = total.filter(|t| *t > 0) {
                    hub.set_update(Update::Installing {
                        version: version.clone(),
                        percent: (received * 100 / total).min(100) as u8,
                    });
                }
            },
            || {},
        )
        .await?;
    if let Err(error) = std::fs::write(marker(hub), &version) {
        tracing::warn!(%error, "could not note the update");
    }
    // On Windows this starts the installer and ends the program.
    update.install(bytes)?;
    Ok(())
}
