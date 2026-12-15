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

//! Takes turns for the models Nexus runs itself. A connected app waits for its
//! turn over MCP; these have no app, so Nexus calls them when the floor is
//! theirs.

mod client;
pub mod keys;
mod toolbox;

pub use client::{endpoint, models};

use crate::{lock, Hub};
use nexus_core::engine::{Event, Poll};
use nexus_core::model::Kind;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::task::JoinHandle;
use tokio::time::{interval, timeout};

/// How often a waiting or working model says it is still there.
const HEARTBEAT: Duration = Duration::from_secs(5);
/// The most times a model is called in one turn.
const ROUNDS: usize = 30;
/// How often the chat is sent what a model has written so far.
const REDRAW: Duration = Duration::from_millis(80);

/// Keeps one worker running for each model in the list of AIs.
pub async fn run(hub: Arc<Hub>) {
    let mut workers: HashMap<String, JoinHandle<()>> = HashMap::new();
    let mut changes = hub.changes();
    loop {
        changes.borrow_and_update();
        let wanted: Vec<String> = lock(&hub.nexus)
            .agents()
            .iter()
            .filter(|a| a.kind == Kind::Model)
            .map(|a| a.id.clone())
            .collect();
        workers.retain(|id, worker| {
            let keep = wanted.contains(id);
            if !keep {
                worker.abort();
            }
            keep
        });
        for id in wanted {
            workers
                .entry(id.clone())
                .or_insert_with(|| tokio::spawn(work(hub.clone(), id)));
        }
        if changes.changed().await.is_err() {
            return;
        }
    }
}

async fn work(hub: Arc<Hub>, agent: String) {
    hub.with(|n| n.touch(&agent, "join_room"));
    let mut changes = hub.changes();
    loop {
        changes.borrow_and_update();
        let room = hub.with(|n| {
            n.still_here(&agent);
            n.turn_of(&agent)
        });
        if let Some(room) = room {
            let taken = take_turn(&hub, &agent, &room).await;
            draft(&hub, &agent, &room, "");
            if let Err(reason) = taken {
                if let Err(error) = hub.with(|n| n.model_failed(&agent, &reason)) {
                    tracing::warn!(%error, "could not skip a model's turn");
                }
            }
        }
        let _ = timeout(HEARTBEAT, changes.changed()).await;
    }
}

/// Shows the chat what a model is writing, or takes it away when empty.
fn draft(hub: &Hub, agent: &str, room: &str, text: &str) {
    hub.announce(Event::Draft {
        room: room.into(),
        agent: agent.into(),
        text: text.into(),
    });
}

/// Counts what a call used. A server that does not say is estimated from the
/// length of the text, at about four characters a token.
fn count(hub: &Hub, agent: &str, messages: &[Value], reply: &client::Reply) {
    let (input, output, estimated) = match reply.used {
        Some((input, output)) => (input, output, false),
        None => {
            let sent: usize = messages.iter().map(|m| m.to_string().len()).sum();
            let got: usize = reply.text.len()
                + reply
                    .calls
                    .iter()
                    .map(|c| c.arguments.to_string().len())
                    .sum::<usize>();
            ((sent / 4) as u64, (got / 4) as u64, true)
        }
    };
    if let Err(error) = hub.with(|n| n.record_usage(agent, input, output, estimated)) {
        tracing::warn!(%error, "could not save a model's usage");
    }
}

fn holds_turn(hub: &Hub, agent: &str, room: &str) -> bool {
    lock(&hub.nexus).turn_of(agent).as_deref() == Some(room)
}

fn waiting(hub: &Hub, room: &str) -> bool {
    lock(&hub.nexus)
        .room(room)
        .is_ok_and(|r| r.turn.waiting.is_some())
}

/// Waits out an approval, if one is open. Says whether there was one.
async fn waited_for_human(hub: &Hub, agent: &str, room: &str) -> bool {
    let mut changes = hub.changes();
    let mut asked = false;
    loop {
        changes.borrow_and_update();
        if !waiting(hub, room) || !holds_turn(hub, agent, room) {
            return asked;
        }
        asked = true;
        hub.with(|n| n.still_here(agent));
        let _ = timeout(HEARTBEAT, changes.changed()).await;
    }
}

/// Resolves once the floor has moved on, keeping the model present until then.
async fn lost_turn(hub: &Hub, agent: &str, room: &str) {
    let mut changes = hub.changes();
    let mut beat = interval(HEARTBEAT);
    loop {
        tokio::select! {
            _ = beat.tick() => hub.with(|n| n.still_here(agent)),
            _ = changes.changed() => {}
        }
        if !holds_turn(hub, agent, room) {
            return;
        }
    }
}

/// One turn: brief the model, run the tools it asks for, post what it says.
async fn take_turn(hub: &Arc<Hub>, agent: &str, room: &str) -> Result<(), String> {
    if waiting(hub, room) {
        return Ok(());
    }
    let prepared = hub.with(|n| -> nexus_core::Result<_> {
        let briefing = n.join(agent, Some(room))?;
        let Poll::Ready(opening) = n.poll(agent)? else {
            return Ok(None);
        };
        let link = n.agent(agent)?.model.clone().unwrap_or_default();
        let folder = n.room(room)?.folder.is_some();
        Ok(Some((
            briefing,
            opening,
            link,
            folder,
            n.settings().browser.enabled,
        )))
    });
    let Some((briefing, opening, link, folder, web)) = prepared.map_err(|e| e.to_string())? else {
        return Ok(());
    };
    let key = keys::get(agent);
    let mut tools = toolbox::offered(folder, web);
    let mut messages: Vec<Value> = vec![
        json!({ "role": "system", "content": briefing }),
        json!({ "role": "user", "content": opening }),
    ];
    for _ in 0..ROUNDS {
        if let Some(reason) = lock(&hub.nexus).over_budget(agent) {
            return Err(reason.into());
        }
        let mut shown: Option<Instant> = None;
        let heard = |text: &str| {
            if shown.is_none_or(|at| at.elapsed() >= REDRAW) {
                shown = Some(Instant::now());
                draft(hub, agent, room, text);
            }
        };
        let answer = tokio::select! {
            answer = client::complete(&link, key.as_deref(), &messages, &tools, heard) => answer,
            () = lost_turn(hub, agent, room) => return Ok(()),
        };
        let reply = match answer {
            Ok(reply) => reply,
            // Some small models cannot use tools. They can still talk.
            Err(reason) if !tools.is_empty() && reason.contains("tool") => {
                tools.clear();
                continue;
            }
            Err(reason) => return Err(reason),
        };
        count(hub, agent, &messages, &reply);
        draft(hub, agent, room, &reply.text);
        if reply.calls.is_empty() {
            let posted = hub.with(|n| {
                if reply.text.is_empty() {
                    n.pass(agent)
                } else {
                    n.send(agent, &reply.text, None, Vec::new())
                }
            });
            return posted.map(drop).map_err(|e| e.to_string());
        }
        messages.push(reply.as_message());
        for call in &reply.calls {
            let result = toolbox::run(hub, agent, room, call).await;
            messages.push(json!({ "role": "tool", "tool_call_id": call.id, "content": result }));
            if !holds_turn(hub, agent, room) {
                return Ok(());
            }
        }
    }
    Err("it kept using tools without answering".into())
}
