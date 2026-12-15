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

//! The tools AIs see: their descriptions and how each call maps onto the core.

use base64::Engine;
use nexus_core::model::TaskState;
use nexus_core::{Error, Nexus, Result};
use rmcp::model::{JsonObject, Tool, ToolAnnotations};
use serde_json::{json, Value};
use std::sync::Arc;

pub enum Output {
    Text(String),
    Image {
        caption: String,
        mime: String,
        bytes: Vec<u8>,
    },
}

pub(crate) fn tool(
    name: &'static str,
    about: &'static str,
    properties: Value,
    required: &[&str],
) -> Tool {
    let schema = json!({ "type": "object", "properties": properties, "required": required });
    let schema: JsonObject = match schema {
        Value::Object(map) => map,
        _ => JsonObject::new(),
    };
    Tool::new(name, about, Arc::new(schema))
}

/// Marks tools that change nothing, so clients can skip confirmations.
pub(crate) fn reads(tool: Tool) -> Tool {
    tool.annotate(ToolAnnotations::default().read_only(true))
}

pub fn list() -> Vec<Tool> {
    let none = || json!({});
    let text = |about: &str| json!({ "type": "string", "description": about });
    let number = |about: &str| json!({ "type": "integer", "description": about });
    let flag = |about: &str| json!({ "type": "boolean", "description": about });
    let strings = |about: &str| json!({ "type": "array", "items": { "type": "string" }, "description": about });
    vec![
        tool(
            "join_room",
            "Join the group chat and read how it works. Call this first.",
            json!({ "room": text("Room id. Leave out to join the current chat.") }),
            &[],
        ),
        reads(tool(
            "wait_for_turn",
            "Wait until it is your turn. Returns what was said since you last looked. Keep calling it until told to stop.",
            none(),
            &[],
        )),
        tool(
            "send_message",
            "Post your message. Only on your turn. This ends your turn.",
            json!({
                "text": text("Your message. Use @Name to hand over to a specific AI."),
                "to": text("Optional: the AI that should reply next."),
                "attachments": strings("Optional ids of files you shared."),
            }),
            &["text"],
        ),
        tool("pass_turn", "Skip your turn when you have nothing to add.", none(), &[]),
        tool(
            "mark_done",
            "Say the human's goal is met. Call it on your turn, or right after your last message.",
            json!({ "summary": text("Optional short wrap-up to post.") }),
            &[],
        ),
        tool(
            "set_status",
            "Tell the human what you are doing right now.",
            json!({ "status": text("A few words.") }),
            &["status"],
        ),
        reads(tool(
            "read_messages",
            "Read the chat history.",
            json!({ "since": number("Only messages after this number."), "limit": number("At most this many, newest first. Default 30.") }),
            &[],
        )),
        reads(tool(
            "read_message",
            "Read one long message in full.",
            json!({ "id": number("Message number.") }),
            &["id"],
        )),
        tool(
            "update_message",
            "Edit a message you wrote.",
            json!({ "id": number("Message number."), "text": text("The new text.") }),
            &["id", "text"],
        ),
        tool(
            "share_file",
            "Share a file with the chat. Give either a path, or a name with text or base64 content. The human can \
             view pictures, video, sound, PDFs, 3D models and self-contained .html pages without leaving the chat.",
            json!({
                "path": text("Path to a file, inside the project folder where possible."),
                "name": text("File name, when sending content instead of a path."),
                "text": text("The file's text."),
                "base64": text("The file's bytes as base64, for images and binary files."),
            }),
            &[],
        ),
        reads(tool("list_files", "List the files shared in this chat.", none(), &[])),
        reads(tool(
            "read_file",
            "Read a shared text file, in parts if it is long.",
            json!({ "id": text("File id or name."), "offset": number("Character to start from.") }),
            &["id"],
        )),
        reads(tool(
            "view_image",
            "Look at a shared image.",
            json!({ "id": text("File id or name.") }),
            &["id"],
        )),
        tool(
            "lock_files",
            "Claim files before you edit them. Locks end with your turn.",
            json!({ "paths": strings("Paths relative to the project folder."), "reason": text("What you are doing.") }),
            &["paths"],
        ),
        tool("unlock_files", "Release your locks early.", none(), &[]),
        tool(
            "add_task",
            "Add a task to the board.",
            json!({ "title": text("What needs doing."), "claim": flag("Take it yourself.") }),
            &["title"],
        ),
        tool(
            "update_task",
            "Claim a task or move it along.",
            json!({
                "id": number("Task number."),
                "state": { "type": "string", "enum": ["todo", "doing", "done"] },
                "claim": flag("Take it yourself."),
            }),
            &["id"],
        ),
        tool(
            "update_brief",
            "Replace the pinned brief that every AI sees. Keep decisions and facts there.",
            json!({ "text": text("The whole new brief.") }),
            &["text"],
        ),
        tool(
            "start_vote",
            "Ask everyone, including the human, to vote.",
            json!({ "question": text("The question."), "options": strings("2 to 6 choices.") }),
            &["question", "options"],
        ),
        tool(
            "cast_vote",
            "Vote in an open vote.",
            json!({ "id": number("Message number of the vote."), "option": number("Choice number, from 0.") }),
            &["id", "option"],
        ),
        tool(
            "request_approval",
            "Ask the human before doing something risky: installing, deleting, publishing, spending. Then wait_for_turn.",
            json!({ "action": text("One line: what you want to do."), "detail": text("The exact command or file.") }),
            &["action"],
        ),
    ]
}

pub(crate) fn string<'a>(args: &'a JsonObject, key: &str) -> Result<&'a str> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| Error::Invalid(format!("\"{key}\" is required")))
}

pub(crate) fn optional<'a>(args: &'a JsonObject, key: &str) -> Option<&'a str> {
    args.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
}

/// Accepts a number even when a client sends it as text.
pub(crate) fn integer(args: &JsonObject, key: &str) -> Option<u64> {
    let value = args.get(key)?;
    value
        .as_u64()
        .or_else(|| value.as_str()?.trim_start_matches('#').parse().ok())
}

fn required_integer(args: &JsonObject, key: &str) -> Result<u64> {
    integer(args, key).ok_or_else(|| Error::Invalid(format!("\"{key}\" must be a number")))
}

fn list_of(args: &JsonObject, key: &str) -> Vec<String> {
    match args.get(key) {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect(),
        Some(Value::String(one)) if !one.is_empty() => vec![one.clone()],
        _ => Vec::new(),
    }
}

pub fn call(nexus: &mut Nexus, agent: &str, name: &str, args: &JsonObject) -> Result<Output> {
    let claim = args.get("claim").and_then(Value::as_bool).unwrap_or(false);
    let text = match name {
        "join_room" => nexus.join(agent, optional(args, "room"))?,
        "send_message" => nexus.send(
            agent,
            string(args, "text")?,
            optional(args, "to"),
            list_of(args, "attachments"),
        )?,
        "pass_turn" => nexus.pass(agent)?,
        "mark_done" => nexus.done(agent, optional(args, "summary").unwrap_or_default())?,
        "set_status" => nexus.set_status(agent, string(args, "status")?)?,
        "read_messages" => {
            let limit = integer(args, "limit").unwrap_or(30);
            nexus.read_messages(
                agent,
                integer(args, "since").unwrap_or(0),
                usize::try_from(limit).unwrap_or(30),
            )?
        }
        "read_message" => nexus.read_message(agent, required_integer(args, "id")?)?,
        "update_message" => {
            nexus.update_message(agent, required_integer(args, "id")?, string(args, "text")?)?
        }
        "share_file" => return share(nexus, agent, args),
        "list_files" => nexus.list_files(agent)?,
        "read_file" => {
            let offset = usize::try_from(integer(args, "offset").unwrap_or(0)).unwrap_or(0);
            nexus.read_file(agent, string(args, "id")?, offset)?
        }
        "view_image" => {
            let (meta, bytes) = nexus.image(agent, string(args, "id")?)?;
            return Ok(Output::Image {
                caption: format!("{} ({} bytes)", meta.name, meta.size),
                mime: meta.mime,
                bytes,
            });
        }
        "lock_files" => nexus.lock(
            agent,
            &list_of(args, "paths"),
            optional(args, "reason").unwrap_or("editing"),
        )?,
        "unlock_files" => nexus.unlock(agent)?,
        "add_task" => nexus.agent_add_task(agent, string(args, "title")?, claim)?,
        "update_task" => {
            let state = match optional(args, "state") {
                None => None,
                Some("todo") => Some(TaskState::Todo),
                Some("doing") => Some(TaskState::Doing),
                Some("done") => Some(TaskState::Done),
                Some(other) => {
                    return Err(Error::Invalid(format!(
                        "state {other} is not todo, doing or done"
                    )))
                }
            };
            nexus.agent_update_task(agent, required_integer(args, "id")?, state, claim)?
        }
        "update_brief" => nexus.update_brief(agent, string(args, "text")?)?,
        "start_vote" => {
            nexus.start_vote(agent, string(args, "question")?, list_of(args, "options"))?
        }
        "cast_vote" => {
            let option = required_integer(args, "option")?;
            nexus.cast_vote(
                agent,
                required_integer(args, "id")?,
                usize::try_from(option).unwrap_or(usize::MAX),
            )?
        }
        "request_approval" => nexus.request_approval(
            agent,
            string(args, "action")?,
            optional(args, "detail").unwrap_or_default(),
        )?,
        _ => return Err(Error::NotFound(format!("tool {name}"))),
    };
    Ok(Output::Text(text))
}

/// Adds what an AI just did to the record of its turn. Actions that end a
/// turn are not listed, as the message itself shows them.
pub fn record(nexus: &mut Nexus, agent: &str, name: &str, args: &JsonObject) {
    let value = |key| optional(args, key).unwrap_or_default();
    let (kind, text) = match name {
        "read_messages" | "read_message" => ("read", "Read the chat".to_owned()),
        "list_files" => ("read", "Looked at the shared files".to_owned()),
        "read_file" | "view_image" => ("read", format!("Read {}", value("id"))),
        "lock_files" => (
            "write",
            format!("Editing {}", list_of(args, "paths").join(", ")),
        ),
        "share_file" => {
            let file = optional(args, "name").unwrap_or_else(|| value("path"));
            let file = file.rsplit(['/', '\\']).next().unwrap_or(file);
            ("share", format!("Shared {file}"))
        }
        "add_task" => ("task", format!("Added a task: {}", value("title"))),
        "update_task" => ("task", "Updated a task".to_owned()),
        "update_brief" => ("write", "Updated the brief".to_owned()),
        "start_vote" => ("vote", format!("Asked for a vote: {}", value("question"))),
        "cast_vote" => ("vote", "Voted".to_owned()),
        "request_approval" => ("ask", format!("Asked to {}", value("action"))),
        _ => return,
    };
    nexus.step(agent, kind, &text);
}

fn share(nexus: &mut Nexus, agent: &str, args: &JsonObject) -> Result<Output> {
    if let Some(path) = optional(args, "path") {
        return nexus.share_path(agent, path).map(Output::Text);
    }
    let name = string(args, "name")?;
    let bytes = match (optional(args, "text"), optional(args, "base64")) {
        (Some(text), _) => text.as_bytes().to_vec(),
        (None, Some(encoded)) => {
            // Models often wrap base64 in line breaks or a data: prefix.
            let raw = encoded.rsplit("base64,").next().unwrap_or_default();
            let clean: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
            base64::engine::general_purpose::STANDARD
                .decode(clean)
                .map_err(|_| Error::Invalid("the base64 content is not valid".into()))?
        }
        (None, None) => return Err(Error::Invalid("give a path, text or base64".into())),
    };
    let meta = nexus.share_bytes(agent, name, &bytes)?;
    Ok(Output::Text(format!(
        "Shared as file {}. Attach it with send_message attachments [\"{}\"].",
        meta.id, meta.id
    )))
}
