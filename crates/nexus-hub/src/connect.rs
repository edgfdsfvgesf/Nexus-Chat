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
use serde_json::{json, Value};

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

/// What an app needs in order to reach this Nexus as one AI.
pub struct Link {
    pub url: String,
    pub token: String,
    /// The program that carries Claude Desktop's messages here.
    pub bridge: String,
}

impl Link {
    pub fn new(agent: &Agent, port: u16) -> Self {
        Self {
            url: format!("http://127.0.0.1:{port}/mcp"),
            token: agent.token.clone(),
            bridge: std::env::current_exe()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|_| "nexus-cli".into()),
        }
    }

    fn bearer(&self) -> String {
        format!("Bearer {}", self.token)
    }

    /// The `nexus` server as each app writes it in JSON.
    pub fn json_server(&self, client: &str) -> Value {
        let headers = json!({ "Authorization": self.bearer() });
        match client {
            "Gemini CLI" => json!({ "httpUrl": self.url, "headers": headers }),
            "Claude Desktop" => json!({
                "command": self.bridge,
                "args": ["bridge"],
                "env": { "NEXUS_URL": self.url, "NEXUS_TOKEN": self.token }
            }),
            _ => json!({ "url": self.url, "headers": headers }),
        }
    }

    pub fn codex_table(&self) -> String {
        format!(
            "[mcp_servers.nexus]\nurl = \"{}\"\nhttp_headers = {{ Authorization = \"{}\" }}\ntool_timeout_sec = 120",
            self.url,
            self.bearer()
        )
    }

    /// The arguments to `claude` that add this server.
    pub fn claude_args(&self) -> Vec<String> {
        let header = format!("Authorization: {}", self.bearer());
        [
            "mcp",
            "add",
            "--transport",
            "http",
            "--scope",
            "user",
            "nexus",
            &self.url,
            "--header",
            &header,
        ]
        .map(str::to_owned)
        .to_vec()
    }

    pub fn claude_line(&self) -> String {
        format!(
            "claude mcp add --transport http --scope user nexus {} --header \"Authorization: {}\"",
            self.url,
            self.bearer()
        )
    }
}

pub fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_default()
}

pub fn guide(agent: &Agent, port: u16, public: Option<&str>) -> Guide {
    let link = Link::new(agent, port);
    let chatgpt = match public {
        Some(base) => format!("{base}/mcp?key={}", agent.token),
        None => "Turn on the public link in Settings, Network & security, to get this address."
            .to_owned(),
    };
    let servers =
        |client: &str| pretty(&json!({ "mcpServers": { "nexus": link.json_server(client) } }));

    let setups = vec![
        Setup {
            client: "Claude Code",
            place: "Run once in a terminal",
            snippet: link.claude_line(),
        },
        Setup {
            client: "Codex",
            place: "Add to config.toml in your .codex folder",
            snippet: link.codex_table(),
        },
        Setup {
            client: "Gemini CLI",
            place: "Add to settings.json in your .gemini folder",
            snippet: servers("Gemini CLI"),
        },
        Setup {
            client: "Claude Desktop",
            place: "Settings, Developer, Edit config. Then restart Claude.",
            snippet: servers("Claude Desktop"),
        },
        Setup {
            client: "Cursor",
            place: "Add to mcp.json in your .cursor folder",
            snippet: servers("Cursor"),
        },
        Setup {
            client: "ChatGPT",
            place: "Settings, Apps, Developer mode, Create. Use the browser version.",
            snippet: chatgpt,
        },
        Setup {
            client: "Other",
            place: "Any app that supports MCP over HTTP",
            snippet: format!("URL: {}\nAuthorization: {}", link.url, link.bearer()),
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
