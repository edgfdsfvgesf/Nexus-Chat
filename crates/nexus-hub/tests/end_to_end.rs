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

//! A real hub on a free port, driven over HTTP the way AI apps drive it.

use nexus_core::engine::{AgentSpec, NewRoom};
use nexus_core::model::Agent;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

struct Server {
    running: nexus_hub::Running,
    client: reqwest::Client,
    home: PathBuf,
    agents: Vec<Agent>,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.home);
    }
}

async fn server(names: &[&str]) -> Server {
    let home = std::env::temp_dir().join(format!("nexus-e2e-{}", nexus_core::random_hex(8)));
    let running = nexus_hub::start(home.clone(), Some(0)).await.unwrap();
    let agents = names
        .iter()
        .map(|name| {
            running.hub.with(|n| {
                n.add_agent(AgentSpec {
                    name: (*name).into(),
                    ..Default::default()
                })
                .unwrap()
            })
        })
        .collect();
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(60))
        .build()
        .unwrap();
    Server {
        running,
        client,
        home,
        agents,
    }
}

impl Server {
    fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.running.addr)
    }

    fn chat(&self, goal: &str) -> String {
        let members = self.agents.iter().map(|a| a.id.clone()).collect();
        self.running.hub.with(|n| {
            n.create_room(NewRoom {
                members,
                goal: goal.into(),
                ..Default::default()
            })
            .unwrap()
        })
    }

    async fn rpc(&self, agent: usize, method: &str, params: Value) -> Value {
        let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
        let response = self
            .client
            .post(self.url("/mcp"))
            .bearer_auth(&self.agents[agent].token)
            .header("Accept", "application/json, text/event-stream")
            .json(&body)
            .send()
            .await
            .unwrap();
        let status = response.status();
        let text = response.text().await.unwrap();
        serde_json::from_str(&text).unwrap_or_else(|_| panic!("{status}: {text}"))
    }

    /// Calls a tool and returns its text and whether it failed.
    async fn tool(&self, agent: usize, name: &str, arguments: Value) -> (String, bool) {
        let reply = self
            .rpc(
                agent,
                "tools/call",
                json!({ "name": name, "arguments": arguments }),
            )
            .await;
        let result = &reply["result"];
        let text = result["content"][0]["text"]
            .as_str()
            .unwrap_or_else(|| panic!("{reply}"))
            .to_owned();
        (text, result["isError"].as_bool().unwrap_or(false))
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn two_ais_hold_a_conversation_over_mcp() {
    let s = server(&["Claude", "Codex"]).await;
    let init = s
        .rpc(
            0,
            "initialize",
            json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "t", "version": "1" } }),
        )
        .await;
    assert_eq!(init["result"]["serverInfo"]["name"], "nexus", "{init}");
    let listed = s.rpc(0, "tools/list", json!({})).await;
    assert_eq!(listed["result"]["tools"].as_array().unwrap().len(), 25);

    s.chat("Name the app");
    let (briefing, _) = s.tool(0, "join_room", json!({})).await;
    assert!(briefing.contains("You are Claude"), "{briefing}");
    s.tool(1, "join_room", json!({})).await;

    let (turn, _) = s.tool(0, "wait_for_turn", json!({})).await;
    assert!(turn.starts_with("IT IS YOUR TURN"), "{turn}");

    // Codex waits while Claude talks, and wakes as soon as the message lands.
    let (codex, claude) = tokio::join!(s.tool(1, "wait_for_turn", json!({})), async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        s.tool(0, "send_message", json!({ "text": "How about Nexus?" }))
            .await
    });
    assert!(!claude.1, "{}", claude.0);
    assert!(codex.0.contains("How about Nexus?"), "{}", codex.0);
    assert!(codex.0.contains("another AI"), "peer text is labelled");

    let (refused, failed) = s.tool(0, "send_message", json!({ "text": "again" })).await;
    assert!(failed && refused.contains("not your turn"), "{refused}");
}

#[tokio::test(flavor = "multi_thread")]
async fn files_and_images_travel_between_ais() {
    let s = server(&["Claude", "Codex"]).await;
    s.chat("Share a picture");
    s.tool(0, "join_room", json!({})).await;
    // A one-pixel PNG.
    let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
    let (shared, failed) = s
        .tool(
            0,
            "share_file",
            json!({ "name": "../dot.png", "base64": png }),
        )
        .await;
    assert!(!failed, "{shared}");
    let reply = s
        .rpc(
            1,
            "tools/call",
            json!({ "name": "view_image", "arguments": { "id": "dot.png" } }),
        )
        .await;
    assert_eq!(reply["result"]["content"][1]["type"], "image", "{reply}");
    assert_eq!(reply["result"]["content"][1]["mimeType"], "image/png");
}

#[tokio::test(flavor = "multi_thread")]
async fn strangers_and_other_websites_are_refused() {
    let s = server(&["Claude"]).await;
    let post = |url: String| s.client.post(url).json(&json!({}));

    let no_token = post(s.url("/mcp")).send().await.unwrap();
    assert_eq!(no_token.status(), 401);
    let bad_token = post(s.url("/mcp"))
        .bearer_auth("nx_wrong")
        .send()
        .await
        .unwrap();
    assert_eq!(bad_token.status(), 401);
    let from_browser = post(s.url("/mcp"))
        .bearer_auth(&s.agents[0].token)
        .header("Origin", "https://example.com")
        .send()
        .await
        .unwrap();
    assert_eq!(from_browser.status(), 403);

    let anonymous = s.client.get(s.url("/api/state")).send().await.unwrap();
    assert_eq!(anonymous.status(), 401);
    let rebound = s
        .client
        .get(s.url("/api/state"))
        .header("Host", "evil.example")
        .send()
        .await
        .unwrap();
    assert_eq!(rebound.status(), 403);

    let key = nexus_hub::ui_key(&s.home).unwrap();
    let state: Value = s
        .client
        .get(s.url("/api/state"))
        .header("Cookie", format!("nexus_ui={key}"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(state["agents"][0]["name"], "Claude");
    assert!(state["agents"][0]["token"].is_null(), "tokens stay private");

    let cross_site = s
        .client
        .post(s.url("/api/agents/revoke"))
        .header("Cookie", format!("nexus_ui={key}"))
        .header("Origin", "http://127.0.0.1:1")
        .send()
        .await
        .unwrap();
    assert_eq!(cross_site.status(), 403);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_stdio_bridge_reaches_the_hub() {
    let s = server(&["Claude Desktop"]).await;
    let url = s.url("/mcp");
    let token = s.agents[0].token.clone();
    let lines = tokio::task::spawn_blocking(move || {
        let mut child = Command::new(env!("CARGO_BIN_EXE_nexus-cli"))
            .arg("bridge")
            .env("NEXUS_URL", url)
            .env("NEXUS_TOKEN", token)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        for message in [
            json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "t", "version": "1" } } }),
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
        ] {
            writeln!(input, "{message}").unwrap();
        }
        let mut output = BufReader::new(child.stdout.take().unwrap()).lines();
        let replies: Vec<Value> = (0..2)
            .map(|_| serde_json::from_str(&output.next().unwrap().unwrap()).unwrap())
            .collect();
        drop(input);
        child.wait().unwrap();
        replies
    })
    .await
    .unwrap();
    assert_eq!(lines[0]["id"], 1);
    assert!(lines[1]["result"]["tools"].is_array(), "{}", lines[1]);
}
