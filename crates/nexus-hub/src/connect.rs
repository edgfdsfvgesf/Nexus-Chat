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

//! Ready-to-paste setup for each kind of AI app.

use nexus_core::model::Agent;
use serde::Serialize;
use serde_json::json;

#[derive(Serialize)]
pub struct Setup {
    pub client: &'static str,
    /// Where the snippet goes.
    pub place: &'static str,
    pub snippet: String,
}

#[derive(Serialize)]
pub struct Guide {
    pub setups: Vec<Setup>,
    /// What to paste into the AI once it is connected.
    pub prompt: String,
}

fn pretty(value: serde_json::Value) -> String {
    serde_json::to_string_pretty(&value).unwrap_or_default()
}

pub fn guide(agent: &Agent, port: u16, public: Option<&str>) -> Guide {
    let url = format!("http://127.0.0.1:{port}/mcp");
    let bearer = format!("Bearer {}", agent.token);
    let exe = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "nexus-cli".into());
    let chatgpt = match public {
        Some(base) => format!("{base}/mcp?key={}", agent.token),
        None => "Turn on the public link in Settings, Network & security, to get this address."
            .to_owned(),
    };

    let setups = vec![
        Setup {
            client: "Claude Code",
            place: "Run once in a terminal",
            snippet: format!(
                "claude mcp add --transport http --scope user nexus {url} --header \"Authorization: {bearer}\""
            ),
        },
        Setup {
            client: "Codex",
            place: "Add to config.toml in your .codex folder",
            snippet: format!(
                "[mcp_servers.nexus]\nurl = \"{url}\"\nhttp_headers = {{ Authorization = \"{bearer}\" }}\ntool_timeout_sec = 120"
            ),
        },
        Setup {
            client: "Gemini CLI",
            place: "Add to settings.json in your .gemini folder",
            snippet: pretty(json!({
                "mcpServers": { "nexus": { "httpUrl": url, "headers": { "Authorization": bearer } } }
            })),
        },
        Setup {
            client: "Claude Desktop",
            place: "Settings, Developer, Edit config. Then restart Claude.",
            snippet: pretty(json!({
                "mcpServers": { "nexus": {
                    "command": exe,
                    "args": ["bridge"],
                    "env": { "NEXUS_URL": url, "NEXUS_TOKEN": agent.token }
                } }
            })),
        },
        Setup {
            client: "Cursor",
            place: "Add to mcp.json in your .cursor folder",
            snippet: pretty(json!({
                "mcpServers": { "nexus": { "url": url, "headers": { "Authorization": bearer } } }
            })),
        },
        Setup {
            client: "ChatGPT",
            place: "Settings, Apps, Developer mode, Create. Use the browser version.",
            snippet: chatgpt,
        },
        Setup {
            client: "Other",
            place: "Any app that supports MCP over HTTP",
            snippet: format!("URL: {url}\nAuthorization: {bearer}"),
        },
    ];

    let prompt = format!(
        "You're {} in a Nexus group chat. Call the nexus join_room tool, then keep calling \
         wait_for_turn and follow each next_step until Nexus tells you to stop. Keep your replies \
         here to one line.",
        agent.name
    );
    Guide { setups, prompt }
}
