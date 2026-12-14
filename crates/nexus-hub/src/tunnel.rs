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

//! An optional public address for web apps such as ChatGPT, using the user's
//! own `cloudflared`. Only `/mcp` is exposed, on its own listener.

use crate::{lock, mcp, Hub};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::net::TcpListener;
use tokio::process::Command;
use tokio::task::JoinHandle;

const CALLS_PER_MINUTE: u32 = 240;
const FAILURES_PER_MINUTE: u32 = 20;

#[derive(Debug, Clone, Default, Serialize)]
pub struct Status {
    pub running: bool,
    pub url: Option<String>,
}

#[derive(Default)]
pub struct Tunnel {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    /// Serving the public listener and watching `cloudflared`.
    tasks: Vec<JoinHandle<()>>,
    url: Option<String>,
    window: Option<Instant>,
    calls: u32,
    failures: u32,
}

impl Tunnel {
    pub fn status(&self) -> Status {
        let inner = lock(&self.inner);
        Status {
            running: !inner.tasks.is_empty(),
            url: inner.url.clone(),
        }
    }

    /// Aborting the watcher drops the child process, which kills it.
    pub fn stop(&self) {
        let mut inner = lock(&self.inner);
        inner.url = None;
        for task in inner.tasks.drain(..) {
            task.abort();
        }
    }

    fn count(&self, pick: impl FnOnce(&mut Inner) -> (&mut u32, u32)) -> bool {
        let mut inner = lock(&self.inner);
        let fresh = inner
            .window
            .is_none_or(|w| w.elapsed() > Duration::from_secs(60));
        if fresh {
            inner.window = Some(Instant::now());
            inner.calls = 0;
            inner.failures = 0;
        }
        let (counter, limit) = pick(&mut inner);
        *counter += 1;
        *counter <= limit
    }

    pub fn allow_call(&self) -> bool {
        self.count(|i| (&mut i.calls, CALLS_PER_MINUTE))
    }

    pub fn allow_failure(&self) -> bool {
        self.count(|i| (&mut i.failures, FAILURES_PER_MINUTE))
    }
}

/// The quick-tunnel address in a line of `cloudflared` output.
fn address_in(line: &str) -> Option<&str> {
    let start = line.find("https://")?;
    let rest = &line[start..];
    let end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || ":/.-".contains(c)))
        .unwrap_or(rest.len());
    let url = rest[..end].trim_end_matches('/');
    let host = url.strip_prefix("https://")?;
    (host.ends_with(".trycloudflare.com") && !host.starts_with("api.")).then_some(url)
}

/// The program to run for the setting. Apps opened from the macOS dock do not
/// get the shell's PATH, so a Homebrew `cloudflared` is looked for by name.
fn cloudflared(setting: &str, os: &str, is_file: impl Fn(&Path) -> bool) -> PathBuf {
    if os == "macos" && setting == "cloudflared" {
        let brewed = ["/opt/homebrew/bin", "/usr/local/bin"]
            .iter()
            .map(|folder| Path::new(folder).join(setting))
            .find(|path| is_file(path));
        if let Some(path) = brewed {
            return path;
        }
    }
    setting.into()
}

pub async fn start(hub: Arc<Hub>) -> anyhow::Result<()> {
    if hub.tunnel.status().running {
        return Ok(());
    }
    let settings = hub.with(|n| n.settings().network.clone());
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let local = format!("http://{}", listener.local_addr()?);

    // An empty config of our own, so the user's other tunnels are not picked up.
    let config = hub.root().join("cloudflared.yml");
    std::fs::write(&config, "no-autoupdate: true\n")?;
    let program = cloudflared(
        &settings.cloudflared_path,
        std::env::consts::OS,
        Path::is_file,
    );
    let mut child = Command::new(program)
        .arg("--config")
        .arg(&config)
        .args(["tunnel", "--url", &local])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| {
            anyhow::anyhow!("could not start cloudflared ({e}). Install it or set its path.")
        })?;
    let Some(output) = child.stderr.take() else {
        anyhow::bail!("could not read from cloudflared");
    };

    let app = mcp::router(hub.clone(), true);
    let server = tokio::spawn(async move {
        if let Err(error) = axum::serve(listener, app).await {
            tracing::warn!(%error, "the public listener stopped");
        }
    });

    let watching = hub.clone();
    let lifetime = Duration::from_secs(settings.tunnel_hours * 3600);
    // Held until the handles are stored, so the watcher cannot finish first.
    let mut inner = lock(&hub.tunnel.inner);
    let watcher = tokio::spawn(async move {
        let _child = child;
        let mut lines = BufReader::new(output).lines();
        let read = async {
            while let Ok(Some(line)) = lines.next_line().await {
                if let Some(url) = address_in(&line) {
                    lock(&watching.tunnel.inner).url = Some(url.to_owned());
                }
            }
        };
        // Ends when cloudflared exits or the time limit passes.
        let _ = tokio::time::timeout(lifetime, read).await;
        watching.tunnel.stop();
    });
    inner.tasks = vec![server, watcher];
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{address_in, cloudflared};
    use std::path::{Path, PathBuf};

    #[test]
    fn a_homebrew_cloudflared_is_found_without_the_shell_path() {
        let brewed = Path::new("/opt/homebrew/bin").join("cloudflared");
        let there = |path: &Path| path == brewed;
        assert_eq!(cloudflared("cloudflared", "macos", there), brewed);
        assert_eq!(
            cloudflared("/mine/cloudflared", "macos", there),
            PathBuf::from("/mine/cloudflared")
        );
        for (os, found) in [("linux", true), ("macos", false)] {
            let got = cloudflared("cloudflared", os, |_| found);
            assert_eq!(got, PathBuf::from("cloudflared"));
        }
    }

    #[test]
    fn finds_only_the_tunnel_address() {
        let line = "2026 INF |  https://quiet-river-1234.trycloudflare.com  |";
        assert_eq!(
            address_in(line),
            Some("https://quiet-river-1234.trycloudflare.com")
        );
        assert_eq!(address_in("see https://developers.cloudflare.com/x"), None);
        assert_eq!(address_in("https://api.trycloudflare.com/tunnel"), None);
    }
}
