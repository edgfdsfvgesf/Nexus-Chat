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

//! Nexus without the window: run the hub, or talk to a running one.

use nexus_core::store::Store;
use serde_json::{json, Value};

const HELP: &str = "nexus-cli serve [--port N] [--home DIR] [--ui DIR]
                             run the hub and print the interface link
nexus-cli bridge             stdio connection for Claude Desktop
nexus-cli chats              list chats
nexus-cli say <chat> <text>  post a message as yourself";

/// Calls the running hub as the signed-in interface.
async fn api(method: reqwest::Method, path: &str, body: Option<Value>) -> anyhow::Result<Value> {
    let root = Store::default_root();
    let port = Store::open(&root)?.settings()?.network.port;
    let client = reqwest::Client::builder().no_proxy().build()?;
    let mut request = client
        .request(method, format!("http://127.0.0.1:{port}/api{path}"))
        .bearer_auth(nexus_hub::ui_key(&root)?);
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request
        .send()
        .await
        .map_err(|_| anyhow::anyhow!("Nexus is not running on port {port}"))?;
    let status = response.status();
    let value: Value = response.json().await.unwrap_or(Value::Null);
    anyhow::ensure!(
        status.is_success(),
        "{}",
        value["error"].as_str().unwrap_or(status.as_str())
    );
    Ok(value)
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("serve") => {
            let flag = |name: &str| {
                let at = args.iter().position(|a| a == name)?;
                args.get(at + 1).map(String::as_str)
            };
            let port = flag("--port").map(str::parse).transpose()?;
            let home = flag("--home").map_or_else(Store::default_root, Into::into);
            // Serve the interface from disk, so edits show on reload.
            if let Some(dir) = flag("--ui") {
                std::env::set_var("NEXUS_UI_DIR", dir);
            }
            let running = nexus_hub::start(home, port).await?;
            println!("Nexus is running.");
            println!("Interface: {}", running.ui_url());
            println!("Press Ctrl+C to stop.");
            tokio::signal::ctrl_c().await?;
        }
        Some("bridge") => nexus_hub::bridge::run().await?,
        Some("chats") => {
            let state = api(reqwest::Method::GET, "/state", None).await?;
            for room in state["rooms"].as_array().into_iter().flatten() {
                println!(
                    "{}  {}",
                    room["id"].as_str().unwrap_or_default(),
                    room["title"].as_str().unwrap_or_default()
                );
            }
        }
        Some("say") if args.len() >= 3 => {
            let body = json!({ "text": args[2..].join(" ") });
            let path = format!("/rooms/{}/messages", args[1]);
            api(reqwest::Method::POST, &path, Some(body)).await?;
        }
        _ => println!("{HELP}"),
    }
    Ok(())
}
