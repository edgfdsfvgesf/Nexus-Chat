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
use nexus_core::model::{Agent, Card, Kind, Message, ModelLink};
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

/// A stand-in for Ollama and friends: asks to write a file, then reports it.
async fn pretend_model() -> String {
    use axum::{routing::post, Json, Router};
    async fn complete(Json(body): Json<Value>) -> Json<Value> {
        let done = body["messages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["role"] == "tool");
        let message = if done {
            json!({ "role": "assistant", "content": "I wrote **page.html**." })
        } else {
            let arguments = json!({ "path": "page.html", "content": "<h1>Hi</h1>" });
            json!({ "role": "assistant", "content": null, "tool_calls": [{
                "id": "a",
                "type": "function",
                "function": { "name": "write_project_file", "arguments": arguments.to_string() },
            }] })
        };
        Json(json!({ "choices": [{ "message": message }] }))
    }
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let address = format!("http://{}/v1", listener.local_addr().unwrap());
    let app = Router::new().route("/v1/chat/completions", post(complete));
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    address
}

fn local_model(s: &Server, url: &str) -> Agent {
    s.running.hub.with(|n| {
        n.add_agent(AgentSpec {
            name: "Local".into(),
            kind: Kind::Model,
            model: Some(ModelLink {
                url: url.into(),
                name: "pretend".into(),
            }),
            ..Default::default()
        })
        .unwrap()
    })
}

/// Waits for something to appear in a chat.
async fn seen<T>(s: &Server, room: &str, find: impl Fn(&[Message]) -> Option<T>) -> T {
    for _ in 0..300 {
        let found = s
            .running
            .hub
            .with(|n| find(&n.room(room).unwrap().messages));
        if let Some(found) = found {
            return found;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let messages = s
        .running
        .hub
        .with(|n| n.room(room).unwrap().messages.clone());
    panic!("it never happened: {messages:#?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_local_model_takes_its_turn_and_asks_before_editing() {
    let s = server(&[]).await;
    let model = local_model(&s, &pretend_model().await);
    let project = s.home.join("project");
    std::fs::create_dir_all(&project).unwrap();
    let room = s.running.hub.with(|n| {
        n.create_room(NewRoom {
            members: vec![model.id.clone()],
            goal: "Make a page".into(),
            folder: Some(project.to_string_lossy().into_owned()),
            ..Default::default()
        })
        .unwrap()
    });

    let request = seen(&s, &room, |messages| {
        messages
            .iter()
            .find(|m| matches!(m.card, Some(Card::Approval { .. })))
            .map(|m| m.id)
    })
    .await;
    assert!(!project.join("page.html").exists(), "written before asking");
    s.running
        .hub
        .with(|n| n.answer_approval(&room, request, true))
        .unwrap();

    seen(&s, &room, |messages| {
        messages
            .iter()
            .any(|m| m.author == model.id && m.text.starts_with("I wrote"))
            .then_some(())
    })
    .await;
    assert_eq!(
        std::fs::read_to_string(project.join("page.html")).unwrap(),
        "<h1>Hi</h1>"
    );
    seen(&s, &room, |messages| {
        messages
            .iter()
            .any(|m| matches!(m.card, Some(Card::Changes { .. })))
            .then_some(())
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_model_that_cannot_be_reached_is_skipped_with_a_reason() {
    let s = server(&[]).await;
    // Nothing listens on port 9, the discard service.
    let model = local_model(&s, "http://127.0.0.1:9/v1");
    let room = s.running.hub.with(|n| {
        n.create_room(NewRoom {
            members: vec![model.id.clone()],
            goal: "Say hello".into(),
            ..Default::default()
        })
        .unwrap()
    });
    seen(&s, &room, |messages| {
        messages
            .iter()
            .any(|m| m.text.starts_with("Local could not reply"))
            .then_some(())
    })
    .await;
    // It does not keep trying, and filling the chat, until someone writes.
    tokio::time::sleep(Duration::from_secs(8)).await;
    let failures = seen(&s, &room, |messages| {
        Some(
            messages
                .iter()
                .filter(|m| m.text.starts_with("Local could not reply"))
                .count(),
        )
    })
    .await;
    assert_eq!(failures, 1);
}

/// A model that answers a few words at a time, the way real servers stream.
async fn streaming_model() -> String {
    use axum::{body::Body, http::header, response::IntoResponse, routing::post, Router};
    use futures_util::stream;

    async fn complete() -> impl IntoResponse {
        let parts = [
            r#"{"choices":[{"delta":{"content":"Héllo "}}]}"#,
            r#"{"choices":[{"delta":{"content":"from a "}}]}"#,
            r#"{"choices":[{"delta":{"content":"stream."},"finish_reason":"stop"}]}"#,
            r#"{"choices":[],"usage":{"prompt_tokens":40,"completion_tokens":6}}"#,
            "[DONE]",
        ];
        let lines: Vec<String> = parts.map(|p| format!("data: {p}\n\n")).to_vec();
        let chunks = stream::unfold(lines.into_iter(), |mut lines| async move {
            let line = lines.next()?;
            tokio::time::sleep(Duration::from_millis(150)).await;
            Some((Ok::<_, std::io::Error>(line), lines))
        });
        (
            [(header::CONTENT_TYPE, "text/event-stream")],
            Body::from_stream(chunks),
        )
    }

    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let address = format!("http://{}/v1", listener.local_addr().unwrap());
    let app = Router::new().route("/v1/chat/completions", post(complete));
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    address
}

impl Server {
    /// A request made the way the app's own window makes it.
    fn ui(&self, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        let key = std::fs::read_to_string(self.home.join("ui-key")).unwrap();
        self.client
            .request(method, self.url(path))
            .header("Cookie", format!("nexus_ui={}", key.trim()))
    }

    async fn state(&self) -> Value {
        self.ui(reqwest::Method::GET, "/api/state")
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap()
    }
}

/// A path as it is written in an address.
fn escaped(path: &str) -> String {
    path.bytes().map(|b| format!("%{b:02X}")).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_streamed_reply_shows_as_it_is_written_and_is_counted() {
    let s = server(&[]).await;
    let model = local_model(&s, &streaming_model().await);
    let mut events = s
        .ui(reqwest::Method::GET, "/api/events")
        .send()
        .await
        .unwrap();
    let room = s.running.hub.with(|n| {
        n.create_room(NewRoom {
            members: vec![model.id.clone()],
            goal: "Say hello".into(),
            ..Default::default()
        })
        .unwrap()
    });

    // Part of the answer arrives before the whole of it.
    let mut heard = String::new();
    while !heard.contains("\"text\":\"Héllo\"") {
        let chunk = events.chunk().await.unwrap().expect("events ended");
        heard.push_str(&String::from_utf8_lossy(&chunk));
    }
    assert!(!heard.contains("from a stream."), "sent all at once");

    seen(&s, &room, |messages| {
        messages
            .iter()
            .any(|m| m.author == model.id && m.text == "Héllo from a stream.")
            .then_some(())
    })
    .await;
    let usage = s.state().await["agents"][0]["usage"].clone();
    assert_eq!(usage["input"], 40, "{usage}");
    assert_eq!(usage["output"], 6, "{usage}");
    assert_eq!(usage["estimated"], false, "{usage}");
}

#[tokio::test(flavor = "multi_thread")]
async fn chats_teams_and_folders_can_be_managed_from_the_window() {
    use reqwest::Method;
    let s = server(&["Claude", "Codex"]).await;
    let room = s.chat("Pick a name");
    let renamed = s
        .ui(Method::PUT, &format!("/api/rooms/{room}"))
        .json(&json!({ "title": "Naming", "members": [s.agents[1].id] }))
        .send()
        .await
        .unwrap();
    assert!(renamed.status().is_success(), "{:?}", renamed.text().await);
    let state = s.state().await;
    assert_eq!(state["rooms"][0]["title"], "Naming");
    assert_eq!(state["rooms"][0]["answered"], false);

    let saved = s
        .ui(Method::POST, "/api/teams")
        .json(&json!({ "name": "Pair", "members": [s.agents[0].id], "mode": "free" }))
        .send()
        .await
        .unwrap();
    assert!(saved.status().is_success());
    let id = s.state().await["teams"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    s.ui(Method::DELETE, &format!("/api/teams/{id}"))
        .send()
        .await
        .unwrap();
    assert!(s.state().await["teams"].as_array().unwrap().is_empty());

    std::fs::create_dir_all(s.home.join("inner")).unwrap();
    std::fs::create_dir_all(s.home.join(".hidden")).unwrap();
    let address = format!("/api/folders?path={}", escaped(&s.home.to_string_lossy()));
    let listing: Value = s
        .ui(Method::GET, &address)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let names: Vec<&str> = listing["folders"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"inner"), "{listing}");
    assert!(!names.contains(&".hidden"), "{listing}");

    // None of it is open to an AI's token.
    let by_ai = s
        .client
        .get(s.url("/api/folders"))
        .bearer_auth(&s.agents[0].token)
        .send()
        .await
        .unwrap();
    assert_eq!(by_ai.status(), 401);
}
