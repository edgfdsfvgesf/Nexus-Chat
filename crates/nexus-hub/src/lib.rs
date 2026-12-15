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

//! The local server: the web interface's API, the MCP endpoint AIs connect to,
//! and the optional public tunnel.

mod api;
pub mod bridge;
mod browser;
mod connect;
mod folders;
mod install;
mod mcp;
mod models;
mod preview;
mod tools;
mod tunnel;
mod update;

pub use update::Update;

use nexus_core::engine::Event;
use nexus_core::store::Store;
use nexus_core::Nexus;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::{broadcast, watch};

/// State shared by every request.
pub struct Hub {
    nexus: Mutex<Nexus>,
    events: broadcast::Sender<Event>,
    /// Bumped on every change, to wake waiting AIs.
    changed: watch::Sender<u64>,
    root: PathBuf,
    ui_key: String,
    port: u16,
    pub(crate) tunnel: tunnel::Tunnel,
    pub(crate) updates: update::Updates,
    pub(crate) browser: browser::Browser,
}

/// A started hub.
pub struct Running {
    pub hub: Arc<Hub>,
    pub addr: SocketAddr,
}

impl Running {
    /// Opening this signs the browser in.
    pub fn ui_url(&self) -> String {
        format!("http://{}/?key={}", self.addr, self.hub.ui_key)
    }
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Hub {
    /// Runs a change against the core, then tells listeners what happened.
    pub fn with<T>(&self, action: impl FnOnce(&mut Nexus) -> T) -> T {
        let (result, events) = {
            let mut nexus = lock(&self.nexus);
            let result = action(&mut nexus);
            (result, nexus.take_events())
        };
        if !events.is_empty() {
            for event in events {
                // No listeners is normal.
                let _ = self.events.send(event);
            }
            self.changed.send_modify(|version| *version += 1);
        }
        result
    }

    /// Tells listeners about something that happened outside the core.
    pub(crate) fn announce(&self, event: Event) {
        // No listeners is normal.
        let _ = self.events.send(event);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.events.subscribe()
    }

    pub(crate) fn changes(&self) -> watch::Receiver<u64> {
        self.changed.subscribe()
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn port(&self) -> u16 {
        self.port
    }
}

/// The secret the interface signs in with, created on first run.
pub fn ui_key(root: &Path) -> std::io::Result<String> {
    let path = root.join("ui-key");
    if let Ok(key) = std::fs::read_to_string(&path) {
        if key.trim().len() >= 32 {
            return Ok(key.trim().to_owned());
        }
    }
    let key = nexus_core::random_hex(24);
    std::fs::create_dir_all(root)?;
    std::fs::write(path, &key)?;
    Ok(key)
}

/// Opens the data folder and serves on loopback. `port` overrides the saved
/// setting; zero picks a free one.
pub async fn start(root: PathBuf, port: Option<u16>) -> anyhow::Result<Running> {
    let port = match port {
        Some(port) => port,
        None => Store::open(&root)?.settings()?.network.port,
    };
    // Bind before loading, so a second copy never touches the same data.
    let listener = TcpListener::bind(("127.0.0.1", port))
        .await
        .map_err(|e| anyhow::anyhow!("port {port} is not free ({e}). Is Nexus already running?"))?;
    let addr = listener.local_addr()?;
    let hub = Arc::new(Hub {
        nexus: Mutex::new(Nexus::open(&root)?),
        events: broadcast::channel(256).0,
        changed: watch::channel(0).0,
        ui_key: ui_key(&root)?,
        root,
        port: addr.port(),
        tunnel: tunnel::Tunnel::default(),
        updates: update::Updates::default(),
        browser: browser::Browser::default(),
    });

    let app = api::router(hub.clone());
    tokio::spawn(async move {
        if let Err(error) = axum::serve(listener, app).await {
            tracing::error!(%error, "the server stopped");
        }
    });

    tokio::spawn(models::run(hub.clone()));

    let ticking = hub.clone();
    tokio::spawn(async move {
        let mut timer = tokio::time::interval(Duration::from_secs(2));
        loop {
            timer.tick().await;
            if let Err(error) = ticking.with(Nexus::tick) {
                tracing::warn!(%error, "housekeeping failed");
            }
            ticking.browser.reap(&ticking).await;
        }
    });

    Ok(Running { hub, addr })
}
