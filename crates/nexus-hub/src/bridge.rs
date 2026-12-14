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

//! Lets apps that only speak MCP over stdin/stdout (Claude Desktop) reach the
//! running hub: each line in is posted, each answer is written back as a line.

use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::mpsc;

struct Bridge {
    client: reqwest::Client,
    url: String,
    token: String,
    /// Agreed during initialize and sent with every later request.
    version: Mutex<Option<String>>,
}

/// The JSON messages in a reply, whether it came as JSON or as an event stream.
fn messages(body: &str) -> Vec<Value> {
    let body = body.trim();
    if body.starts_with('{') || body.starts_with('[') {
        return serde_json::from_str(body).ok().into_iter().collect();
    }
    body.lines()
        .filter_map(|line| line.strip_prefix("data:"))
        .filter_map(|data| serde_json::from_str(data.trim()).ok())
        .collect()
}

impl Bridge {
    async fn send(&self, line: &str) -> reqwest::Result<reqwest::Response> {
        let mut request = self
            .client
            .post(&self.url)
            .bearer_auth(&self.token)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json, text/event-stream")
            .body(line.to_owned());
        if let Some(version) = crate::lock(&self.version).clone() {
            request = request.header("MCP-Protocol-Version", version);
        }
        request.send().await
    }

    async fn post(&self, line: String) -> Result<Vec<Value>, String> {
        let mut attempts = 0;
        let response = loop {
            match self.send(&line).await {
                Ok(response) => break response,
                // Nothing reached Nexus, so it is safe to try again while it restarts.
                Err(error) if error.is_connect() && attempts < 5 => {
                    attempts += 1;
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
                Err(_) => return Err("Nexus is not running. Start it and try again.".into()),
            }
        };
        let status = response.status();
        let body = response.text().await.map_err(|e| e.to_string())?;
        if status.as_u16() == 401 {
            return Err("Nexus rejected the token. Copy the setup again from Nexus.".into());
        }
        let found = messages(&body);
        if found.is_empty() && !status.is_success() {
            return Err(format!("Nexus answered {status}"));
        }
        Ok(found)
    }

    async fn forward(&self, line: String, out: mpsc::Sender<String>) {
        let id = serde_json::from_str::<Value>(&line)
            .ok()
            .and_then(|v| v.get("id").cloned());
        let replies = match self.post(line).await {
            Ok(replies) => replies,
            // Only requests can be answered; notifications are dropped.
            Err(error) => id
                .map(|id| {
                    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32000, "message": error } })
                })
                .into_iter()
                .collect(),
        };
        for reply in replies {
            if let Some(version) = reply["result"]["protocolVersion"].as_str() {
                *crate::lock(&self.version) = Some(version.to_owned());
            }
            let _ = out.send(reply.to_string()).await;
        }
    }
}

/// Runs until the app closes stdin. Reads `NEXUS_URL` and `NEXUS_TOKEN`.
pub async fn run() -> anyhow::Result<()> {
    let token = std::env::var("NEXUS_TOKEN")
        .map_err(|_| anyhow::anyhow!("set NEXUS_TOKEN to this AI's token"))?;
    let url = std::env::var("NEXUS_URL").unwrap_or_else(|_| "http://127.0.0.1:7777/mcp".into());
    let bridge = Arc::new(Bridge {
        client: reqwest::Client::builder().no_proxy().build()?,
        url,
        token,
        version: Mutex::new(None),
    });

    let (out, mut pending) = mpsc::channel::<String>(64);
    let writer = tokio::spawn(async move {
        let mut stdout = tokio::io::stdout();
        while let Some(line) = pending.recv().await {
            let sent = async {
                stdout.write_all(line.as_bytes()).await?;
                stdout.write_all(b"\n").await?;
                stdout.flush().await
            };
            if sent.await.is_err() {
                break;
            }
        }
    });

    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    let mut initialized = false;
    while let Some(line) = lines.next_line().await? {
        if line.trim().is_empty() {
            continue;
        }
        // The first exchange sets the protocol version, so it goes alone.
        // After that, calls run side by side so a long wait blocks nothing.
        if initialized {
            let (bridge, out) = (bridge.clone(), out.clone());
            tokio::spawn(async move { bridge.forward(line, out).await });
        } else {
            bridge.forward(line, out.clone()).await;
            initialized = true;
        }
    }
    drop(out);
    writer.await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::messages;

    #[test]
    fn reads_json_and_event_streams() {
        assert_eq!(messages(r#"{"id":1}"#).len(), 1);
        assert_eq!(messages("event: message\ndata: {\"id\":1}\n\n").len(), 1);
        assert!(messages("").is_empty());
    }
}
