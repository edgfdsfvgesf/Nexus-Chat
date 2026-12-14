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

//! The web browser inside each chat: the Edge, Chrome or Chromium already on
//! this computer, run without a window. Each chat gets its own private session that
//! the AIs drive and the person watches. Nothing from the person's own browser
//! is in it, and nothing is kept once Nexus closes.

mod cdp;
mod proxy;
#[cfg(unix)]
mod reaper;
mod search;
pub mod tools;

use crate::{lock, Hub};
use base64::Engine as _;
use cdp::Cdp;
use nexus_core::engine::Event;
use nexus_core::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::process::{Child, Command};
use tokio::sync::broadcast;

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 800;
/// Characters of page text returned at once.
const CHUNK: usize = 6000;
/// An unused browser is closed after this long, to give the memory back.
const IDLE: Duration = Duration::from_secs(20 * 60);
const LOAD: Duration = Duration::from_secs(15);
const SEARCH_HOME: &str = "https://www.bing.com/";

/// What the interface shows about a chat's browser.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Page {
    pub url: String,
    pub title: String,
    /// Who did the last thing in it.
    pub by: String,
    /// Whether an AI is in the middle of something.
    pub busy: bool,
}

/// What the person does in the live picture.
#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "lowercase")]
pub enum Input {
    Open { url: String },
    Click { x: f64, y: f64 },
    Scroll { x: f64, y: f64, dy: f64 },
    Key { key: String },
    Text { text: String },
    Back,
    Forward,
    Reload,
    Close,
}

struct View {
    page: Page,
    target: String,
    frames: broadcast::Sender<Arc<str>>,
}

#[derive(Clone)]
struct Tab {
    cdp: Arc<Cdp>,
    session: String,
    context: String,
    /// One action at a time per tab.
    gate: Arc<tokio::sync::Mutex<()>>,
}

/// The browser process and everything it starts. Edge may hand over to another
/// process and let the first one exit, so whether it runs is judged by the
/// connection, not by this.
struct Process {
    _child: Child,
    /// Ends them with Nexus, however Nexus ends.
    #[cfg(windows)]
    _job: Option<win32job::Job>,
    #[cfg(unix)]
    _reaper: Option<reaper::Reaper>,
}

struct Running {
    _process: Process,
    cdp: Arc<Cdp>,
    tabs: HashMap<String, Tab>,
    used: Instant,
}

#[derive(Default)]
pub struct Browser {
    running: tokio::sync::Mutex<Option<Running>>,
    /// By chat.
    views: Mutex<HashMap<String, View>>,
    proxy: tokio::sync::OnceCell<u16>,
    search: search::Search,
    /// Result pages by address, to answer the browser with.
    results: Mutex<HashMap<String, String>>,
}

fn failed(what: impl std::fmt::Display) -> Error {
    Error::Invalid(format!("browser: {what}"))
}

/// Where Edge, Chrome or Chromium is installed on each system, best first.
/// Parameters stand in for the real system, so every case can be tested anywhere.
fn places(os: &str, var: impl Fn(&str) -> Option<OsString>, home: Option<&Path>) -> Vec<PathBuf> {
    match os {
        "windows" => {
            let roots: Vec<OsString> = ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"]
                .into_iter()
                .filter_map(var)
                .collect();
            [
                "Microsoft/Edge/Application/msedge.exe",
                "Google/Chrome/Application/chrome.exe",
            ]
            .iter()
            .flat_map(|program| roots.iter().map(move |root| Path::new(root).join(program)))
            .collect()
        }
        "macos" => {
            let folders: Vec<PathBuf> = [
                Some(PathBuf::from("/Applications")),
                home.map(|h| h.join("Applications")),
            ]
            .into_iter()
            .flatten()
            .collect();
            ["Google Chrome", "Microsoft Edge", "Chromium"]
                .iter()
                .flat_map(|name| {
                    let program = format!("{name}.app/Contents/MacOS/{name}");
                    folders.iter().map(move |folder| folder.join(&program))
                })
                .collect()
        }
        _ => {
            let path = var("PATH").unwrap_or_default();
            // A relative entry would run whatever sits in the current folder.
            let mut folders: Vec<PathBuf> = std::env::split_paths(&path)
                .filter(|folder| folder.has_root())
                .collect();
            folders.extend(["/usr/bin", "/usr/local/bin"].map(PathBuf::from));
            let on_path = |name: &'static str| folders.iter().map(move |f| f.join(name));
            [
                "microsoft-edge-stable",
                "microsoft-edge",
                "google-chrome-stable",
                "google-chrome",
                "chromium",
            ]
            .into_iter()
            .flat_map(on_path)
            .chain([PathBuf::from("/snap/bin/chromium")])
            .chain(on_path("chromium-browser"))
            .collect()
        }
    }
}

/// The browser already installed on this computer.
fn executable() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("NEXUS_BROWSER") {
        return Some(path.into());
    }
    places(
        std::env::consts::OS,
        |name| std::env::var_os(name),
        std::env::home_dir().as_deref(),
    )
    .into_iter()
    .find(|path| path.is_file())
}

/// The folder for the browser's throwaway profiles. A snap may not write to
/// Nexus's data folder, which sits inside a hidden one.
fn profiles(program: &Path, data: &Path, home: Option<&Path>) -> PathBuf {
    match home {
        Some(home) if program.starts_with("/snap") => {
            home.join("snap/chromium/common/nexus-browser")
        }
        _ => data.to_path_buf(),
    }
}

/// Where typed text leads.
#[derive(Debug, PartialEq, Eq)]
enum Destination {
    Address(String),
    Search(String),
}

/// A web address as it is, a bare host name over https, and anything else as
/// words to search for.
fn destination(input: &str) -> Result<Destination> {
    let input = input.trim();
    if input.is_empty() {
        return Err(failed("give an address or something to search for"));
    }
    let lower = input.to_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return Ok(Destination::Address(input.to_owned()));
    }
    let one_word = !input.contains(char::is_whitespace);
    if one_word && (lower.contains("://") || lower.starts_with("javascript:"))
        || ["data:", "file:", "about:", "edge:", "chrome:"]
            .iter()
            .any(|scheme| lower.starts_with(scheme))
    {
        return Err(failed("only http and https addresses can be opened"));
    }
    if one_word && input.contains('.') && !input.starts_with('.') && !input.ends_with('.') {
        return Ok(Destination::Address(format!("https://{input}")));
    }
    Ok(Destination::Search(input.to_owned()))
}

fn encoded(query: &str) -> String {
    query
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

async fn launch(home: &Path, proxy: u16) -> Result<(Process, Arc<Cdp>)> {
    let program = executable().ok_or_else(|| failed("Edge, Chrome or Chromium was not found"))?;
    let home = profiles(&program, home, std::env::home_dir().as_deref());
    // Edge reads a relative path as relative to its own folder, and fails.
    let home = std::path::absolute(home)?;
    // A fresh profile each time, so nothing carries over. Old ones are removed
    // when nothing holds them any more.
    let _ = std::fs::remove_dir_all(&home);
    let profile = home.join(nexus_core::random_hex(6));
    std::fs::create_dir_all(&profile)?;
    let mut command = Command::new(program);
    // Keeps a throwaway profile from asking for the keychain or keyring.
    if cfg!(target_os = "macos") {
        command.arg("--use-mock-keychain");
    } else if cfg!(target_os = "linux") {
        command.arg("--password-store=basic");
    }
    // An AppImage points this at its own libraries, which would break the browser.
    if std::env::var_os("APPIMAGE").is_some() {
        command.env_remove("LD_LIBRARY_PATH");
    }
    // Its own group, so that its helpers can be ended along with it.
    #[cfg(unix)]
    command.process_group(0);
    let child = command
        .arg("--headless=new")
        .arg("--remote-debugging-port=0")
        .arg(format!("--user-data-dir={}", profile.display()))
        .arg(format!("--proxy-server=http://127.0.0.1:{proxy}"))
        // Chromium skips the proxy for loopback unless told otherwise.
        .arg("--proxy-bypass-list=<-loopback>")
        // Keep everything inside the proxy.
        .arg("--disable-quic")
        .arg("--force-webrtc-ip-handling-policy=disable_non_proxied_udp")
        .arg(format!("--window-size={WIDTH},{HEIGHT}"))
        .args([
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-background-networking",
            "--disable-component-update",
            "--disable-sync",
            "--disable-extensions",
            "--mute-audio",
            "about:blank",
        ])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    // Grouped at once, so a start that fails leaves nothing behind.
    let process = Process {
        #[cfg(windows)]
        _job: job_for(&child),
        #[cfg(unix)]
        _reaper: child.id().and_then(|id| {
            reaper::watch(id)
                .inspect_err(|error| tracing::warn!(%error, "cannot watch over the browser"))
                .ok()
        }),
        _child: child,
    };

    // The browser writes the port it picked into its profile.
    let note = profile.join("DevToolsActivePort");
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let text = std::fs::read_to_string(&note).unwrap_or_default();
        let mut lines = text.lines();
        if let (Some(port), Some(path)) = (lines.next(), lines.next()) {
            // Written a moment before it listens, so a refusal is retried.
            if let Ok(cdp) = Cdp::connect(&format!("ws://127.0.0.1:{port}{path}")).await {
                return Ok((process, Arc::new(cdp)));
            }
        }
        if Instant::now() > deadline {
            return Err(failed("it did not start"));
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[cfg(windows)]
fn job_for(child: &Child) -> Option<win32job::Job> {
    let mut limits = win32job::ExtendedLimitInfo::new();
    limits.limit_kill_on_job_close();
    let job = win32job::Job::create_with_limit_info(&limits).ok()?;
    job.assign_process(child.raw_handle()? as isize).ok()?;
    Some(job)
}

impl Browser {
    pub fn available(&self) -> bool {
        executable().is_some()
    }

    pub fn page(&self, room: &str) -> Option<Page> {
        lock(&self.views).get(room).map(|v| v.page.clone())
    }

    fn update(&self, hub: &Hub, room: &str, change: impl FnOnce(&mut Page)) {
        if let Some(view) = lock(&self.views).get_mut(room) {
            change(&mut view.page);
        }
        hub.announce(Event::Browser { room: room.into() });
    }

    /// The chat's tab, starting the browser and the tab if needed.
    async fn tab(&self, hub: &Arc<Hub>, room: &str) -> Result<Tab> {
        let proxy = *self.proxy.get_or_try_init(proxy::start).await?;
        let mut slot = self.running.lock().await;
        if slot.as_mut().is_some_and(|r| !r.cdp.alive()) {
            *slot = None;
            lock(&self.views).clear();
        }
        if slot.is_none() {
            let (process, cdp) = launch(&hub.root().join("browser"), proxy).await?;
            listen(hub.clone(), cdp.clone());
            cdp.call(
                None,
                "Target.setDiscoverTargets",
                json!({ "discover": true }),
            )
            .await
            .map_err(failed)?;
            *slot = Some(Running {
                _process: process,
                cdp,
                tabs: HashMap::new(),
                used: Instant::now(),
            });
        }
        let running = slot.as_mut().ok_or_else(|| failed("it is not running"))?;
        running.used = Instant::now();
        if let Some(tab) = running.tabs.get(room) {
            return Ok(tab.clone());
        }

        let cdp = running.cdp.clone();
        let call = |session, method, params| {
            let cdp = cdp.clone();
            async move {
                let session: Option<String> = session;
                cdp.call(session.as_deref(), method, params)
                    .await
                    .map_err(failed)
            }
        };
        let text = |value: &Value, key: &str| value[key].as_str().unwrap_or_default().to_owned();
        let context = text(
            &call(None, "Target.createBrowserContext", json!({})).await?,
            "browserContextId",
        );
        call(
            None,
            "Browser.setDownloadBehavior",
            json!({ "behavior": "deny", "browserContextId": context }),
        )
        .await?;
        let target = text(
            &call(
                None,
                "Target.createTarget",
                json!({ "url": "about:blank", "browserContextId": context, "width": WIDTH, "height": HEIGHT, "newWindow": true }),
            )
            .await?,
            "targetId",
        );
        let session = text(
            &call(
                None,
                "Target.attachToTarget",
                json!({ "targetId": target, "flatten": true }),
            )
            .await?,
            "sessionId",
        );
        let on = Some(session.clone());
        call(on.clone(), "Page.enable", json!({})).await?;
        call(
            on.clone(),
            "Emulation.setDeviceMetricsOverride",
            json!({ "width": WIDTH, "height": HEIGHT, "deviceScaleFactor": 1, "mobile": false }),
        )
        .await?;
        // Result pages are answered from here, not fetched.
        call(
            on.clone(),
            "Fetch.enable",
            json!({ "patterns": [{ "urlPattern": format!("{}*", search::RESULTS) }] }),
        )
        .await?;
        // Links that would open a new window stay in this one.
        call(
            on,
            "Page.addScriptToEvaluateOnNewDocument",
            json!({ "source": "window.open = (u) => { if (u) location.href = u; return null; };\
                addEventListener('click', (e) => { const a = e.target.closest?.('a[target]'); if (a) a.target = '_self'; }, true);" }),
        )
        .await?;

        let tab = Tab {
            cdp,
            session,
            context,
            gate: Arc::default(),
        };
        running.tabs.insert(room.into(), tab.clone());
        lock(&self.views).insert(
            room.into(),
            View {
                page: Page::default(),
                target,
                frames: broadcast::channel(4).0,
            },
        );
        Ok(tab)
    }

    /// The tab, only if the chat already has a page open.
    async fn current(&self, room: &str) -> Result<Tab> {
        let mut slot = self.running.lock().await;
        let running = slot.as_mut();
        running
            .and_then(|r| {
                r.used = Instant::now();
                r.tabs.get(room).cloned()
            })
            .ok_or_else(|| failed("no page is open in this chat. Use browser_open first"))
    }

    /// Opens an address or searches. True when the search had to fall back to
    /// a search site, whose results are often weak.
    async fn go(&self, hub: &Hub, tab: &Tab, to: &Destination) -> Result<bool> {
        match to {
            Destination::Address(url) => self.navigate(tab, url).await.map(|()| false),
            Destination::Search(words) => self.search(hub, tab, words).await,
        }
    }

    async fn search(&self, hub: &Hub, tab: &Tab, words: &str) -> Result<bool> {
        let key = hub.with(|n| n.settings().browser.search_key.clone());
        let Some(found) = self.search.find(words, &key).await else {
            self.search_site(tab, words).await?;
            return Ok(true);
        };
        let address = search::address(words);
        {
            let mut results = lock(&self.results);
            if results.len() >= 100 {
                results.clear();
            }
            results.insert(address.clone(), search::page(words, &found));
        }
        self.navigate(tab, &address).await?;
        Ok(false)
    }

    /// The last resort, when no search service answers: a search engine's own box.
    async fn search_site(&self, tab: &Tab, words: &str) -> Result<()> {
        self.navigate(tab, SEARCH_HOME).await?;
        let ready = evaluate(
            tab,
            "(() => { const box = document.querySelector('#sb_form_q'); if (!box) return false;\
             box.focus(); box.select(); return true; })()",
        )
        .await?;
        if ready.as_bool() != Some(true) {
            let url = format!("{SEARCH_HOME}search?q={}", encoded(words));
            return self.navigate(tab, &url).await;
        }
        run(tab, "Input.insertText", json!({ "text": words })).await?;
        let events = tab.cdp.events();
        press(tab, "Enter").await?;
        settle(tab, events).await;
        Ok(())
    }

    async fn navigate(&self, tab: &Tab, url: &str) -> Result<()> {
        let events = tab.cdp.events();
        let result = run(tab, "Page.navigate", json!({ "url": url })).await?;
        if let Some(error) = result["errorText"].as_str().filter(|e| !e.is_empty()) {
            return Err(failed(
                if error.contains("TUNNEL") || error.contains("PROXY") {
                    "that address could not be reached. This computer and private networks are blocked"
                        .to_owned()
                } else {
                    format!("the page did not load ({error}). This computer and private networks are blocked, and a site may be refusing")
                },
            ));
        }
        settle(tab, events).await;
        Ok(())
    }

    async fn history(&self, tab: &Tab, step: i64) -> Result<()> {
        let history = run(tab, "Page.getNavigationHistory", json!({})).await?;
        let at = history["currentIndex"].as_i64().unwrap_or(0) + step;
        let entry = usize::try_from(at)
            .ok()
            .and_then(|at| history["entries"][at]["id"].as_i64())
            .ok_or_else(|| failed("there is no page in that direction"))?;
        run(
            tab,
            "Page.navigateToHistoryEntry",
            json!({ "entryId": entry }),
        )
        .await?;
        tokio::time::sleep(Duration::from_millis(900)).await;
        Ok(())
    }

    async fn picture(&self, tab: &Tab) -> Result<String> {
        let shot = run(
            tab,
            "Page.captureScreenshot",
            json!({ "format": "jpeg", "quality": 60 }),
        )
        .await?;
        Ok(shot["data"].as_str().unwrap_or_default().to_owned())
    }

    /// The picture a new viewer starts from. A request made while the page is being
    /// replaced is never answered, so ask again soon instead of waiting it out.
    async fn first_picture(&self, tab: &Tab) -> Result<String> {
        let mut tries = 0;
        loop {
            let shot = tab
                .cdp
                .call_within(
                    Duration::from_millis(1500),
                    Some(&tab.session),
                    "Page.captureScreenshot",
                    json!({ "format": "jpeg", "quality": 60 }),
                )
                .await;
            tries += 1;
            match shot {
                Ok(shot) => return Ok(shot["data"].as_str().unwrap_or_default().to_owned()),
                Err(_) if tries < 6 => {}
                Err(error) => return Err(failed(error)),
            }
        }
    }

    /// A JPEG of what the page looks like now.
    pub(crate) async fn screenshot(&self, room: &str) -> Result<Vec<u8>> {
        let tab = self.current(room).await?;
        let data = self.picture(&tab).await?;
        base64::engine::general_purpose::STANDARD
            .decode(data)
            .map_err(failed)
    }

    /// The live picture: what is there now, then every change.
    pub async fn watch(&self, room: &str) -> Result<(String, broadcast::Receiver<Arc<str>>)> {
        let tab = self.current(room).await?;
        let frames = lock(&self.views)
            .get(room)
            .map(|v| v.frames.subscribe())
            .ok_or_else(|| failed("no page is open in this chat"))?;
        let now = self.first_picture(&tab).await?;
        // A cast outlives its last viewer until the page next moves, and the browser
        // refuses to start a second one, so end any that is left over first.
        let _ = run(&tab, "Page.stopScreencast", json!({})).await;
        let cast = run(
            &tab,
            "Page.startScreencast",
            json!({ "format": "jpeg", "quality": 55, "maxWidth": WIDTH, "maxHeight": HEIGHT }),
        )
        .await;
        match cast {
            // Another viewer started it a moment ago; its frames serve this one too.
            Err(error) if !error.to_string().contains("already active") => Err(error),
            _ => Ok((now, frames)),
        }
    }

    pub async fn input(&self, hub: &Arc<Hub>, room: &str, input: Input) -> Result<()> {
        if matches!(input, Input::Close) {
            self.close(hub, room).await;
            return Ok(());
        }
        let tab = match &input {
            Input::Open { .. } => self.tab(hub, room).await?,
            _ => self.current(room).await?,
        };
        let _turn = tab.gate.lock().await;
        self.update(hub, room, |p| p.by = "You".into());
        match input {
            Input::Open { url } => {
                self.go(hub, &tab, &destination(&url)?).await?;
            }
            Input::Click { x, y } => click(&tab, x, y).await?,
            Input::Scroll { x, y, dy } => scroll(&tab, x, y, dy).await?,
            Input::Key { key } => press(&tab, &key).await?,
            Input::Text { text } => {
                run(&tab, "Input.insertText", json!({ "text": text })).await?;
            }
            Input::Back => self.history(&tab, -1).await?,
            Input::Forward => self.history(&tab, 1).await?,
            Input::Reload => {
                run(&tab, "Page.reload", json!({})).await?;
            }
            Input::Close => {}
        }
        Ok(())
    }

    pub async fn close(&self, hub: &Hub, room: &str) {
        let mut slot = self.running.lock().await;
        if let Some(running) = slot.as_mut() {
            if let Some(tab) = running.tabs.remove(room) {
                let _ = running
                    .cdp
                    .call(
                        None,
                        "Target.disposeBrowserContext",
                        json!({ "browserContextId": tab.context }),
                    )
                    .await;
            }
        }
        lock(&self.views).remove(room);
        hub.announce(Event::Browser { room: room.into() });
    }

    /// Closes the whole browser, for example when it is turned off.
    pub async fn shut(&self, hub: &Hub) {
        let rooms: Vec<String> = lock(&self.views).keys().cloned().collect();
        // Asked nicely first; dropping it ends whatever is left.
        if let Some(running) = self.running.lock().await.take() {
            let _ = running.cdp.call(None, "Browser.close", json!({})).await;
        }
        lock(&self.views).clear();
        for room in rooms {
            hub.announce(Event::Browser { room });
        }
    }

    /// Gives the memory back when nobody has used or watched it for a while.
    pub(crate) async fn reap(&self, hub: &Hub) {
        let watched = lock(&self.views)
            .values()
            .any(|v| v.frames.receiver_count() > 0);
        let idle = !watched
            && self
                .running
                .try_lock()
                .is_ok_and(|r| r.as_ref().is_some_and(|r| r.used.elapsed() > IDLE));
        if idle {
            self.shut(hub).await;
        }
    }
}

/// Waits for a page to finish loading and show something.
async fn settle(tab: &Tab, mut events: broadcast::Receiver<Value>) {
    let loaded = async {
        loop {
            match events.recv().await {
                Ok(e) if e["method"] == "Page.loadEventFired" && e["sessionId"] == *tab.session => {
                    break
                }
                Err(broadcast::error::RecvError::Closed) => break,
                _ => {}
            }
        }
    };
    // A page that never settles is still worth reading.
    let _ = tokio::time::timeout(LOAD, loaded).await;
    // Many pages draw their text a moment after loading.
    for _ in 0..10 {
        tokio::time::sleep(Duration::from_millis(300)).await;
        let drawn = evaluate(tab, "document.body?.innerText.length || 0").await;
        if drawn.is_ok_and(|n| n.as_u64().is_some_and(|n| n > 200)) {
            break;
        }
    }
}

async fn run(tab: &Tab, method: &str, params: Value) -> Result<Value> {
    tab.cdp
        .call(Some(&tab.session), method, params)
        .await
        .map_err(failed)
}

async fn evaluate(tab: &Tab, expression: &str) -> Result<Value> {
    let result = run(
        tab,
        "Runtime.evaluate",
        json!({ "expression": expression, "returnByValue": true }),
    )
    .await?;
    Ok(result["result"]["value"].clone())
}

async fn click(tab: &Tab, x: f64, y: f64) -> Result<()> {
    for kind in ["mouseMoved", "mousePressed", "mouseReleased"] {
        let button = if kind == "mouseMoved" { "none" } else { "left" };
        run(
            tab,
            "Input.dispatchMouseEvent",
            json!({ "type": kind, "x": x, "y": y, "button": button, "clickCount": 1 }),
        )
        .await?;
    }
    Ok(())
}

async fn scroll(tab: &Tab, x: f64, y: f64, dy: f64) -> Result<()> {
    run(
        tab,
        "Input.dispatchMouseEvent",
        json!({ "type": "mouseWheel", "x": x, "y": y, "deltaX": 0, "deltaY": dy.clamp(-2000.0, 2000.0) }),
    )
    .await?;
    Ok(())
}

/// Presses one of the keys that is not just a character.
async fn press(tab: &Tab, key: &str) -> Result<()> {
    let code = match key {
        "Enter" => 13,
        "Tab" => 9,
        "Escape" => 27,
        "Backspace" => 8,
        "Delete" => 46,
        "ArrowLeft" => 37,
        "ArrowUp" => 38,
        "ArrowRight" => 39,
        "ArrowDown" => 40,
        "PageUp" => 33,
        "PageDown" => 34,
        "Home" => 36,
        "End" => 35,
        _ => return Err(failed(format!("unknown key {key}"))),
    };
    let text = if key == "Enter" { "\r" } else { "" };
    for kind in ["keyDown", "keyUp"] {
        run(
            tab,
            "Input.dispatchKeyEvent",
            json!({ "type": kind, "key": key, "code": key, "windowsVirtualKeyCode": code, "text": if kind == "keyDown" { text } else { "" } }),
        )
        .await?;
    }
    Ok(())
}

/// Follows what happens in the browser on its own.
fn listen(hub: Arc<Hub>, cdp: Arc<Cdp>) {
    let mut events = cdp.events();
    // The sender inside `cdp` must not keep itself alive through this task.
    let cdp = Arc::downgrade(&cdp);
    tokio::spawn(async move {
        loop {
            let event = match events.recv().await {
                Ok(event) => event,
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => break,
            };
            let Some(cdp) = cdp.upgrade() else { break };
            let params = event["params"].clone();
            let session = event["sessionId"].as_str().map(str::to_owned);
            match event["method"].as_str() {
                Some("Page.screencastFrame") => {
                    let Some(session) = session else { continue };
                    let watched = hub.browser.frame(&hub, &session, &params).await;
                    // Acknowledging asks for the next frame.
                    tokio::spawn(async move {
                        let (method, ack) = if watched {
                            (
                                "Page.screencastFrameAck",
                                json!({ "sessionId": params["sessionId"] }),
                            )
                        } else {
                            ("Page.stopScreencast", json!({}))
                        };
                        let _ = cdp.call(Some(&session), method, ack).await;
                    });
                }
                // A waiting dialog would freeze the page.
                Some("Page.javascriptDialogOpening") => {
                    tokio::spawn(async move {
                        let _ = cdp
                            .call(
                                session.as_deref(),
                                "Page.handleJavaScriptDialog",
                                json!({ "accept": false }),
                            )
                            .await;
                    });
                }
                Some("Fetch.requestPaused") => {
                    let answer = hub.browser.answer(&params);
                    tokio::spawn(async move {
                        let _ = cdp
                            .call(session.as_deref(), "Fetch.fulfillRequest", answer)
                            .await;
                    });
                }
                Some("Target.targetInfoChanged") => {
                    hub.browser.retitle(&hub, &params["targetInfo"]);
                }
                _ => {}
            }
        }
    });
}

impl Browser {
    /// Hands a frame to whoever is watching. False when nobody is.
    async fn frame(&self, hub: &Hub, session: &str, params: &Value) -> bool {
        let room = {
            let slot = self.running.lock().await;
            slot.as_ref().and_then(|r| {
                r.tabs
                    .iter()
                    .find(|(_, t)| t.session == session)
                    .map(|(room, _)| room.clone())
            })
        };
        let _ = hub;
        let Some(room) = room else { return false };
        let views = lock(&self.views);
        let Some(view) = views.get(&room) else {
            return false;
        };
        let data: Arc<str> = params["data"].as_str().unwrap_or_default().into();
        view.frames.send(data).is_ok()
    }

    /// What to send back for a result page the browser asked for.
    fn answer(&self, params: &Value) -> Value {
        let url = params["request"]["url"].as_str().unwrap_or_default();
        let body = lock(&self.results).get(url).cloned().unwrap_or_else(|| {
            "<!doctype html><title>Search</title><p>Search again from the address bar.</p>".into()
        });
        json!({
            "requestId": params["requestId"],
            "responseCode": 200,
            "responseHeaders": [{ "name": "Content-Type", "value": "text/html; charset=utf-8" }],
            "body": base64::engine::general_purpose::STANDARD.encode(body),
        })
    }

    fn retitle(&self, hub: &Hub, info: &Value) {
        let target = info["targetId"].as_str().unwrap_or_default();
        let room = {
            let mut views = lock(&self.views);
            let found = views.iter_mut().find(|(_, v)| v.target == target);
            found.map(|(room, view)| {
                let url = info["url"].as_str().unwrap_or_default();
                view.page.url = if url == "about:blank" {
                    String::new()
                } else {
                    url.into()
                };
                view.page.title = info["title"].as_str().unwrap_or_default().into();
                room.clone()
            })
        };
        if let Some(room) = room {
            hub.announce(Event::Browser { room });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_text_becomes_an_address_or_a_search() {
        let address = |text: &str| Destination::Address(text.into());
        assert_eq!(
            destination("example.com").unwrap(),
            address("https://example.com")
        );
        assert_eq!(
            destination("http://a.test/x").unwrap(),
            address("http://a.test/x")
        );
        assert_eq!(
            destination("rust async book").unwrap(),
            Destination::Search("rust async book".into())
        );
        assert_eq!(encoded("a b&c"), "a%20b%26c");
        for refused in [
            "file:///c:/",
            "javascript:alert(1)",
            "edge://settings",
            "ftp://x",
        ] {
            assert!(destination(refused).is_err(), "{refused}");
        }
    }

    #[test]
    fn each_system_is_searched_where_it_installs_browsers() {
        let none = |_: &str| None;
        let mac = places("macos", none, Some(Path::new("/h")));
        for found in [
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
            "/h/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
            "/Applications/Chromium.app/Contents/MacOS/Chromium",
        ] {
            assert!(mac.contains(&PathBuf::from(found)), "{found}");
        }
        let linux = places("linux", |name| (name == "PATH").then(|| "/p".into()), None);
        for found in ["/p/google-chrome", "/p/microsoft-edge", "/p/chromium"] {
            assert!(linux.contains(&PathBuf::from(found)), "{found}");
        }
        // Ubuntu's chromium-browser only hands over to the snap, so the snap
        // has to be found first to get a profile folder it can write to.
        let at = |wanted: &str| linux.iter().position(|p| p == Path::new(wanted));
        assert!(at("/snap/bin/chromium") < at("/p/chromium-browser"));
        let windows = places(
            "windows",
            |name| (name == "ProgramFiles").then(|| "/pf".into()),
            None,
        );
        assert_eq!(
            windows[0],
            Path::new("/pf").join("Microsoft/Edge/Application/msedge.exe")
        );
    }

    #[test]
    fn a_snap_browser_gets_a_profile_it_can_write_to() {
        let (data, home) = (Path::new("/d/browser"), Some(Path::new("/h")));
        assert_eq!(
            profiles(Path::new("/snap/bin/chromium"), data, home),
            PathBuf::from("/h/snap/chromium/common/nexus-browser")
        );
        assert_eq!(profiles(Path::new("/usr/bin/chromium"), data, home), data);
    }

    #[tokio::test]
    #[ignore = "needs an installed browser; the build checks run it on every system"]
    async fn the_installed_browser_starts_and_ends() {
        let dir = std::env::temp_dir().join(format!("nexus-browser-{}", nexus_core::random_hex(6)));
        let proxy = proxy::start().await.expect("proxy");
        let (process, cdp) = launch(&dir, proxy).await.expect("start");
        cdp.call(None, "Browser.getVersion", json!({}))
            .await
            .expect("answer");
        drop(process);
        for _ in 0..100 {
            if !cdp.alive() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert!(!cdp.alive(), "the browser is still running");
        let _ = std::fs::remove_dir_all(dir);
    }
}
