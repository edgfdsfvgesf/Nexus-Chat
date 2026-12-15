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

//! The service that owns all state. Every change goes through here, is saved,
//! and is queued as an [`Event`] for whoever is listening.

mod agent;
mod human;
mod teamwork;
mod text;

pub use agent::Poll;
pub use human::{AgentSpec, Control, NewRoom};
pub use teamwork::RoomChange;

use crate::model::{Agent, Card, Message, Room, Step, TaskState, Team, Work, HUMAN, SYSTEM};
use crate::settings::{DoneRule, Settings};
use crate::store::Store;
use crate::turns::{self, Ending, Member};
use crate::usage::Ledger;
use crate::{files, unix_millis, workspace, Error, Result};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

/// An AI that has not called in this long is treated as away.
const PRESENT_MS: u64 = 90_000;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
// Events are short-lived, so the larger message variant is not worth boxing.
#[allow(clippy::large_enum_variant)]
pub enum Event {
    Message {
        room: String,
        message: Message,
    },
    Room {
        room: String,
    },
    Rooms,
    Agents,
    Settings,
    /// The state of the app's own updater changed.
    Update,
    /// The page shown in a chat's browser changed.
    Browser {
        room: String,
    },
    /// What a model Nexus runs has written so far. Empty once it is done with.
    Draft {
        room: String,
        agent: String,
        text: String,
    },
    /// Saved teams or token counts changed.
    Extras,
    Notify {
        kind: &'static str,
        body: String,
    },
}

/// What Nexus remembers about a connected AI between calls. Not saved.
#[derive(Debug, Clone, Default)]
pub(crate) struct Presence {
    pub last_seen: u64,
    /// Long polls currently open.
    pub polling: u32,
    pub status: String,
    /// Times of recent tool calls, for the usage meter.
    pub calls: Vec<u64>,
    /// Names of tools this AI has used, for the connection test.
    pub used: Vec<String>,
    /// The room this AI last joined.
    pub bound: Option<String>,
    /// Highest message id delivered, per room.
    pub cursor: HashMap<String, u64>,
    /// The halt it has already been told about, as `(room, last human message)`.
    pub told_halt: Option<(String, u64)>,
    /// What it has done in the turn it holds.
    pub steps: Vec<Step>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PresenceView {
    pub id: String,
    pub present: bool,
    pub status: String,
    pub calls_last_hour: usize,
    pub used: Vec<String>,
    pub steps: Vec<Step>,
}

pub struct Nexus {
    pub(crate) store: Store,
    pub(crate) settings: Settings,
    pub(crate) agents: Vec<Agent>,
    pub(crate) rooms: BTreeMap<String, Room>,
    pub(crate) presence: HashMap<String, Presence>,
    /// Latest snapshot of each room's project folder.
    shots: HashMap<String, workspace::Snapshot>,
    /// Folder state when the current turn began.
    baselines: HashMap<String, workspace::Snapshot>,
    events: Vec<Event>,
    teams: Vec<Team>,
    ledger: Ledger,
    /// Added to the clock, so tests can move time forward.
    skew: u64,
}

pub(crate) fn members<'a>(
    ids: &[String],
    agents: &'a [Agent],
    presence: &HashMap<String, Presence>,
    now: u64,
) -> Vec<Member<'a>> {
    ids.iter()
        .filter_map(|id| agents.iter().find(|a| &a.id == id))
        .map(|agent| Member {
            agent,
            present: presence
                .get(&agent.id)
                .is_some_and(|p| p.polling > 0 || now.saturating_sub(p.last_seen) < PRESENT_MS),
        })
        .collect()
}

impl Nexus {
    pub fn open(root: impl Into<PathBuf>) -> Result<Self> {
        let store = Store::open(root)?;
        let settings = store.settings()?;
        let agents = store.agents()?;
        let teams = store.teams()?;
        let ledger = store.usage();
        let mut rooms: BTreeMap<String, Room> = store
            .rooms()?
            .into_iter()
            .map(|r| (r.id.clone(), r))
            .collect();
        let days = settings.data.delete_after_days;
        if days > 0 {
            let cutoff = unix_millis().saturating_sub(days * 86_400_000);
            let old: Vec<String> = rooms
                .values()
                .filter(|r| r.turn.last_activity.max(r.created) < cutoff)
                .map(|r| r.id.clone())
                .collect();
            for id in old {
                store.delete_room(&id)?;
                rooms.remove(&id);
            }
        }
        // Nobody is mid-turn after a restart.
        for room in rooms.values_mut() {
            if let Some(id) = room.turn.floor.take() {
                room.turn.queue.insert(0, id);
            }
            room.locks.clear();
        }
        Ok(Self {
            store,
            settings,
            agents,
            rooms,
            presence: HashMap::new(),
            shots: HashMap::new(),
            baselines: HashMap::new(),
            events: Vec::new(),
            teams,
            ledger,
            skew: 0,
        })
    }

    pub fn now(&self) -> u64 {
        unix_millis() + self.skew
    }

    /// Moves the clock forward. For tests.
    pub fn advance_clock(&mut self, millis: u64) {
        self.skew += millis;
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    pub(crate) fn emit(&mut self, event: Event) {
        self.events.push(event);
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn agents(&self) -> &[Agent] {
        &self.agents
    }

    pub fn agent(&self, id: &str) -> Result<&Agent> {
        self.agents
            .iter()
            .find(|a| a.id == id)
            .ok_or_else(|| Error::NotFound(format!("AI {id}")))
    }

    /// The AI that owns a token, comparing in constant time.
    pub fn agent_by_token(&self, token: &str) -> Option<&Agent> {
        self.agents.iter().find(|a| {
            a.token.len() == token.len()
                && a.token
                    .bytes()
                    .zip(token.bytes())
                    .fold(0, |diff, (x, y)| diff | (x ^ y))
                    == 0
        })
    }

    pub fn rooms(&self) -> impl Iterator<Item = &Room> {
        self.rooms.values()
    }

    pub fn room(&self, id: &str) -> Result<&Room> {
        self.rooms
            .get(id)
            .ok_or_else(|| Error::NotFound(format!("chat {id}")))
    }

    pub(crate) fn room_mut(&mut self, id: &str) -> Result<&mut Room> {
        self.rooms
            .get_mut(id)
            .ok_or_else(|| Error::NotFound(format!("chat {id}")))
    }

    pub fn presence(&self) -> Vec<PresenceView> {
        let now = self.now();
        let ids: Vec<String> = self.agents.iter().map(|a| a.id.clone()).collect();
        members(&ids, &self.agents, &self.presence, now)
            .into_iter()
            .map(|m| {
                let p = self.presence.get(&m.agent.id).cloned().unwrap_or_default();
                PresenceView {
                    id: m.agent.id.clone(),
                    present: m.present,
                    status: p.status,
                    calls_last_hour: p
                        .calls
                        .iter()
                        .filter(|t| now.saturating_sub(**t) < 3_600_000)
                        .count(),
                    used: p.used,
                    steps: p.steps,
                }
            })
            .collect()
    }

    /// Notes something an AI did, if it holds the turn right now.
    pub fn step(&mut self, agent: &str, kind: &str, text: &str) {
        let now = self.now();
        let Some(since) = self
            .rooms
            .values()
            .find(|r| r.turn.floor.as_deref() == Some(agent))
            .map(|r| r.turn.floor_since)
        else {
            return;
        };
        let steps = &mut self.presence.entry(agent.into()).or_default().steps;
        let text: String = text.trim().chars().take(120).collect();
        let repeat = steps
            .last()
            .is_some_and(|s| s.kind == kind && s.text == text);
        if repeat || steps.len() >= 40 {
            return;
        }
        steps.push(Step {
            at: now.saturating_sub(since),
            kind: kind.into(),
            text,
        });
        self.emit(Event::Agents);
    }

    /// The record to attach to the message that ends a turn.
    pub(crate) fn work_of(&mut self, room: &str, agent: &str) -> Option<Work> {
        let turn = &self.rooms.get(room)?.turn;
        if turn.floor.as_deref() != Some(agent) {
            return None;
        }
        let ms = self.now().saturating_sub(turn.floor_since);
        let steps = self
            .presence
            .get_mut(agent)
            .map(|p| std::mem::take(&mut p.steps))
            .unwrap_or_default();
        Some(Work { ms, steps })
    }

    /// Saves a room and announces the change.
    pub(crate) fn save(&mut self, room: &str) -> Result<()> {
        let data = self.room(room)?;
        self.store.save_room(data)?;
        self.emit(Event::Room { room: room.into() });
        Ok(())
    }

    /// Adds a message to the log and returns its id.
    pub(crate) fn post(&mut self, room: &str, mut message: Message) -> Result<u64> {
        let now = self.now();
        let scan = self.settings.files.secret_scan;
        let data = self.room_mut(room)?;
        message.id = data.messages.last().map_or(1, |m| m.id + 1);
        message.at = now;
        if scan && message.author != SYSTEM {
            message.warning = files::secret_warning(&message.text);
        }
        if message.author != SYSTEM {
            data.turn.last_activity = now;
        }
        data.messages.push(message.clone());
        self.store.append_message(room, &message)?;
        self.emit(Event::Message {
            room: room.into(),
            message: message.clone(),
        });
        Ok(message.id)
    }

    pub(crate) fn note(&mut self, room: &str, text: impl Into<String>) -> Result<()> {
        self.post(
            room,
            Message {
                author: SYSTEM.into(),
                text: text.into(),
                ..Default::default()
            },
        )?;
        Ok(())
    }

    /// Changes one message in place.
    pub(crate) fn edit(
        &mut self,
        room: &str,
        id: u64,
        change: impl FnOnce(&mut Message),
    ) -> Result<()> {
        let data = self.room_mut(room)?;
        let message = data
            .messages
            .iter_mut()
            .find(|m| m.id == id)
            .ok_or_else(|| Error::NotFound(format!("message {id}")))?;
        change(message);
        let message = message.clone();
        self.store.append_message(room, &message)?;
        self.emit(Event::Message {
            room: room.into(),
            message,
        });
        Ok(())
    }

    fn folder_of(&self, room: &str) -> Option<PathBuf> {
        let folder = self.rooms.get(room)?.folder.as_ref()?;
        let path = PathBuf::from(folder);
        (self.settings.files.snapshots && path.is_dir()).then_some(path)
    }

    pub(crate) fn blobs(&self, room: &str) -> PathBuf {
        self.store.room_dir(room).join("snapshots")
    }

    fn shoot(&mut self, room: &str) -> Option<workspace::Snapshot> {
        let folder = self.folder_of(room)?;
        let previous = self.shots.remove(room).unwrap_or_default();
        // A folder that cannot be read just means no undo for this turn.
        let shot = workspace::snapshot(&folder, &self.blobs(room), &previous).ok()?;
        self.shots.insert(room.into(), shot.clone());
        Some(shot)
    }

    /// Offers the floor to the next AI in line.
    pub(crate) fn grant(&mut self, room: &str) -> Result<()> {
        let now = self.now();
        let Some(data) = self.rooms.get_mut(room) else {
            return Ok(());
        };
        let list = members(&data.members, &self.agents, &self.presence, now);
        if turns::assign_floor(data, &list, now).is_some() {
            self.begin_turn(room)?;
        }
        Ok(())
    }

    pub(crate) fn begin_turn(&mut self, room: &str) -> Result<()> {
        if let Some(holder) = self.room(room)?.turn.floor.clone() {
            self.presence.entry(holder).or_default().steps.clear();
        }
        if let Some(shot) = self.shoot(room) {
            self.baselines.insert(room.into(), shot);
        }
        self.save(room)
    }

    /// Reports what the floor holder changed and releases their locks.
    pub(crate) fn wrap_turn(&mut self, room: &str) -> Result<bool> {
        let Some(agent) = self.room(room)?.turn.floor.clone() else {
            return Ok(false);
        };
        let mut wrote = false;
        if let Some(before) = self.baselines.remove(room) {
            if let Some(after) = self.shoot(room) {
                let mut changed = workspace::changes(&before, &after, &self.blobs(room));
                if self.settings.files.locks {
                    let locks = &self.room(room)?.locks;
                    for change in &mut changed {
                        change.unlocked = !locks.iter().any(|l| {
                            l.owner == agent
                                && (change.path == l.path
                                    || change.path.starts_with(&format!("{}/", l.path)))
                        });
                    }
                }
                if !changed.is_empty() {
                    wrote = true;
                    self.post(
                        room,
                        Message {
                            author: agent.clone(),
                            text: "Changed files during this turn.".into(),
                            card: Some(Card::Changes {
                                files: changed,
                                undone: false,
                            }),
                            ..Default::default()
                        },
                    )?;
                }
            }
        }
        self.room_mut(room)?.locks.retain(|l| l.owner != agent);
        if let Some(p) = self.presence.get_mut(&agent) {
            p.status.clear();
        }
        Ok(wrote)
    }

    /// Ends the current turn normally and moves on.
    pub(crate) fn finish_turn(&mut self, room: &str, ending: Ending) -> Result<()> {
        let wrote = self.wrap_turn(room)?;
        let now = self.now();
        let max = self.settings.conversation.max_replies;
        let data = self.room_mut(room)?;
        let had_queue = !data.turn.queue.is_empty();
        let list = members(&data.members.clone(), &self.agents, &self.presence, now);
        let data = self
            .rooms
            .get_mut(room)
            .ok_or_else(|| Error::NotFound(format!("chat {room}")))?;
        turns::end_turn(data, &list, ending, max);
        let turn = &data.turn;
        let hit_limit = turn.replies >= max && matches!(ending, Ending::Spoke(_));
        let ran_out = turn.queue.is_empty() && !had_queue;
        if hit_limit {
            self.note(room, "Reply limit reached. Send a message to keep going.")?;
        } else if ran_out && !self.room(room)?.turn.passed.is_empty() {
            self.note(room, "Everyone has passed. Your turn.")?;
        }
        if matches!(ending, Ending::Spoke(_)) {
            self.catch_loop(room)?;
        }
        self.follow_with_review(room, wrote)?;
        self.grant(room)?;
        self.save(room)
    }

    /// Takes the floor away without counting it as a reply.
    pub(crate) fn drop_floor(&mut self, room: &str) -> Result<()> {
        self.wrap_turn(room)?;
        let turn = &mut self.room_mut(room)?.turn;
        if let Some(id) = turn.floor.take() {
            turn.last_speaker = Some(id);
        }
        Ok(())
    }

    /// Pauses the room when AIs keep handing back the same words.
    fn catch_loop(&mut self, room: &str) -> Result<()> {
        if !self.settings.conversation.detect_loops {
            return Ok(());
        }
        let data = self.room(room)?;
        let recent: Vec<&Message> = data
            .messages
            .iter()
            .rev()
            .take_while(|m| m.author != HUMAN)
            .filter(|m| m.author != SYSTEM && m.card.is_none())
            .take(3)
            .collect();
        let repeating = recent.len() == 3
            && recent
                .windows(2)
                .all(|pair| turns::similarity(&pair[0].text, &pair[1].text) > 0.85);
        if repeating {
            self.room_mut(room)?.turn.paused = true;
            self.note(room, "Paused: the AIs were repeating each other.")?;
        }
        Ok(())
    }

    /// Records that an AI says the goal is met.
    pub(crate) fn mark_done(&mut self, room: &str, agent: &str) -> Result<()> {
        let data = self.room_mut(room)?;
        if !data.turn.done.iter().any(|d| d == agent) {
            data.turn.done.push(agent.into());
        }
        let ids = data.members.clone();
        let done = data.turn.done.clone();
        let all = members(&ids, &self.agents, &self.presence, self.now())
            .iter()
            .filter(|m| m.agent.role != crate::model::Role::Lurker)
            .all(|m| done.contains(&m.agent.id));
        if all || self.settings.conversation.done_rule == DoneRule::Confirm {
            let name = self.agent(agent)?.name.clone();
            let line = if all {
                "Everyone agrees the goal is done.".to_owned()
            } else {
                format!("{name} says the goal is done. Reply to keep going.")
            };
            self.drop_floor(room)?;
            self.room_mut(room)?.turn.queue.clear();
            self.note(room, line.clone())?;
            if self.settings.notifications.done {
                self.emit(Event::Notify {
                    kind: "done",
                    body: line,
                });
            }
        } else if self.room(room)?.turn.floor.as_deref() == Some(agent) {
            return self.finish_turn(room, Ending::Passed);
        }
        self.save(room)
    }

    /// Housekeeping: skip silent AIs, offer free floors, put quiet rooms to sleep.
    pub fn tick(&mut self) -> Result<()> {
        let now = self.now();
        let timeout = self.settings.conversation.turn_timeout_secs * 1000;
        let sleep = self.settings.conversation.sleep_minutes * 60_000;
        let ids: Vec<String> = self.rooms.keys().cloned().collect();
        for id in ids {
            let room = self.room(&id)?;
            let turn = &room.turn;
            if turn.asleep || turn.stopped || turn.paused || turn.waiting.is_some() {
                continue;
            }
            let listening = members(&room.members, &self.agents, &self.presence, now)
                .iter()
                .any(|m| m.present);
            if listening && turn.last_human > 0 && now.saturating_sub(turn.last_activity) > sleep {
                self.drop_floor(&id)?;
                self.room_mut(&id)?.turn.asleep = true;
                self.note(&id, "The room is asleep. Send a message to wake it.")?;
                self.save(&id)?;
                continue;
            }
            if turn.thinking.is_some() {
                self.chase_thinkers(&id, timeout)?;
                self.grant(&id)?;
                continue;
            }
            let Some(holder) = turn.floor.clone() else {
                self.grant(&id)?;
                continue;
            };
            let seen = self.presence.get(&holder).map_or(0, |p| p.last_seen);
            if now.saturating_sub(seen.max(turn.floor_since)) > timeout {
                let name = self
                    .agent(&holder)
                    .map(|a| a.name.clone())
                    .unwrap_or(holder);
                let line = format!("{name} went quiet, so their turn was skipped.");
                self.note(&id, line.clone())?;
                if self.settings.notifications.dropped {
                    self.emit(Event::Notify {
                        kind: "dropped",
                        body: line,
                    });
                }
                self.finish_turn(&id, Ending::Passed)?;
            }
        }
        Ok(())
    }

    /// Open tasks as short lines.
    pub(crate) fn task_lines(&self, room: &Room) -> Vec<String> {
        room.tasks
            .iter()
            .filter(|t| t.state != TaskState::Done)
            .map(|t| {
                let owner = t
                    .owner
                    .as_ref()
                    .and_then(|o| self.agent(o).ok())
                    .map_or("unclaimed", |a| a.name.as_str());
                let state = match t.state {
                    TaskState::Doing => "in progress",
                    _ => "to do",
                };
                format!("  {}. {} ({owner}, {state})", t.id, t.title)
            })
            .collect()
    }
}
