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

//! The tools a model run by Nexus can use: the chat tools every AI has, the
//! chat's browser, and careful access to the project folder.

use super::{client::Call, waited_for_human};
use crate::{browser, lock, tools, Hub};
use nexus_core::{project, Error, Result};
use rmcp::model::{JsonObject, Tool};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;

/// Nexus calls the model on its turn, so these have nothing to do. Pictures
/// are left out because many models cannot see.
const NOT_OFFERED: [&str; 4] = ["join_room", "wait_for_turn", "view_image", "browser_look"];

fn project_tools() -> Vec<Tool> {
    let text = |about: &str| json!({ "type": "string", "description": about });
    let path = || text("Path relative to the project folder.");
    vec![
        tools::tool(
            "list_folder",
            "List the files in the project folder.",
            json!({ "path": text("A folder inside it. Leave out for everything.") }),
            &[],
        ),
        tools::tool(
            "read_project_file",
            "Read a file in the project folder.",
            json!({ "path": path(), "offset": json!({ "type": "integer" }) }),
            &["path"],
        ),
        tools::tool(
            "search_project",
            "Find the lines in the project that contain some text.",
            json!({ "query": text("The text to look for.") }),
            &["query"],
        ),
        tools::tool(
            "write_project_file",
            "Create a file in the project folder, or replace all of it.",
            json!({ "path": path(), "content": text("The whole file.") }),
            &["path", "content"],
        ),
        tools::tool(
            "edit_project_file",
            "Change one part of a file. old_text must appear exactly once.",
            json!({ "path": path(), "old_text": text("The text to replace."), "new_text": text("What replaces it.") }),
            &["path", "old_text", "new_text"],
        ),
    ]
}

/// What to offer this turn, in the shape the API expects.
pub fn offered(folder: bool, web: bool) -> Vec<Value> {
    let mut all = tools::list();
    if web {
        all.extend(browser::tools::list());
    }
    if folder {
        all.extend(project_tools());
    }
    all.into_iter()
        .filter(|t| !NOT_OFFERED.contains(&t.name.as_ref()))
        .map(|t| {
            json!({
                "type": "function",
                "function": {
                    "name": t.name,
                    "description": t.description,
                    "parameters": *t.input_schema,
                },
            })
        })
        .collect()
}

/// Runs one call and describes the result. Failures are described too, so the
/// model can read them and try something else.
pub async fn run(hub: &Arc<Hub>, agent: &str, room: &str, call: &Call) -> String {
    let args = call.arguments.as_object().cloned().unwrap_or_default();
    match dispatch(hub, agent, room, &call.name, &args).await {
        Ok(text) => text,
        Err(error) => format!("That did not work: {error}"),
    }
}

async fn dispatch(
    hub: &Arc<Hub>,
    agent: &str,
    room: &str,
    name: &str,
    args: &JsonObject,
) -> Result<String> {
    if NOT_OFFERED.contains(&name) {
        return Err(Error::NotFound(format!("tool {name}")));
    }
    if name.starts_with("browser_") {
        return browser::tools::call(hub, agent, name, args)
            .await
            .map(described);
    }
    if matches!(name, "write_project_file" | "edit_project_file") {
        return change(hub, agent, room, name, args).await;
    }
    if matches!(name, "list_folder" | "read_project_file" | "search_project") {
        return look(hub, agent, room, name, args);
    }
    let before = lock(&hub.nexus)
        .room(room)?
        .messages
        .last()
        .map_or(0, |m| m.id);
    let output = hub.with(|n| {
        let output = tools::call(n, agent, name, args)?;
        tools::record(n, agent, name, args);
        Ok::<_, Error>(output)
    })?;
    let mut text = described(output);
    if waited_for_human(hub, agent, room).await {
        let news = hub.with(|n| n.read_messages(agent, before, 6))?;
        text = format!("The human has answered:\n{news}");
    }
    Ok(text)
}

fn described(output: tools::Output) -> String {
    match output {
        tools::Output::Text(text) => text,
        tools::Output::Image { caption, .. } => caption,
    }
}

fn folder(hub: &Hub, room: &str) -> Result<PathBuf> {
    lock(&hub.nexus)
        .room(room)?
        .folder
        .clone()
        .map(PathBuf::from)
        .ok_or_else(|| Error::NotFound("a project folder for this chat".into()))
}

fn look(hub: &Hub, agent: &str, room: &str, name: &str, args: &JsonObject) -> Result<String> {
    let root = folder(hub, room)?;
    let (step, text) = match name {
        "list_folder" => (
            "Looked through the project".to_owned(),
            project::list(&root, tools::optional(args, "path")),
        ),
        "search_project" => {
            let query = tools::string(args, "query")?;
            (
                format!("Searched for {query}"),
                project::search(&root, query),
            )
        }
        _ => {
            let path = tools::string(args, "path")?;
            let offset = usize::try_from(tools::integer(args, "offset").unwrap_or(0)).unwrap_or(0);
            (format!("Read {path}"), project::read(&root, path, offset))
        }
    };
    hub.with(|n| n.step(agent, "read", &step));
    text
}

async fn change(
    hub: &Arc<Hub>,
    agent: &str,
    room: &str,
    name: &str,
    args: &JsonObject,
) -> Result<String> {
    let root = folder(hub, room)?;
    let path = tools::string(args, "path")?.to_owned();
    if hub.with(|n| n.room(room).map(|r| r.turn.thinking.is_some()))? {
        return Err(Error::Denied(
            "this is the thinking round. Describe the change; you can make it on your turn".into(),
        ));
    }
    if !hub.with(|n| n.may_edit(agent))? {
        hub.with(|n| n.request_editing(agent, &path))?;
        waited_for_human(hub, agent, room).await;
        if !hub.with(|n| n.may_edit(agent))? {
            return Err(Error::Denied(
                "the human has not allowed you to edit files. Describe the change instead".into(),
            ));
        }
    }
    hub.with(|n| n.lock(agent, std::slice::from_ref(&path), "editing"))?;
    if name == "write_project_file" {
        let content = args
            .get("content")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::Invalid("\"content\" is required".into()))?;
        project::write(&root, &path, content)?;
    } else {
        let old = tools::string(args, "old_text")?;
        let new = args
            .get("new_text")
            .and_then(Value::as_str)
            .unwrap_or_default();
        project::replace(&root, &path, old, new)?;
    }
    hub.with(|n| n.step(agent, "write", &format!("Edited {path}")));
    Ok(format!("Saved {path}."))
}
