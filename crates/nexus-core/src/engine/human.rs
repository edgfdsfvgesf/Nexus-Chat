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

//! What the person at the keyboard can do.

use super::{members, Event, Nexus};
use crate::model::{
    Agent, Card, FileMeta, Kind, Message, Mode, Role, Room, Task, TaskState, TurnState, HUMAN,
    SYSTEM,
};
use crate::settings::Settings;
use crate::{files, random_hex, turns, workspace, Error, Result};
use serde::Deserialize;
use std::fs;

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct NewRoom {
    pub title: String,
    pub mode: Option<Mode>,
    pub members: Vec<String>,
    pub folder: Option<String>,
    pub goal: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct AgentSpec {
    pub name: String,
    pub color: String,
    pub kind: Kind,
    pub client: String,
    pub role: Role,
    pub persona: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "action", rename_all = "lowercase")]
pub enum Control {
    Pause,
    Resume,
    Stop,
    Skip,
    Give { agent: String },
    Mode { mode: Mode },
}

const COLORS: [&str; 6] = [
    "#f2b48c", "#77dcd3", "#8fb6ff", "#e7a1d8", "#c6e48b", "#ffcf7d",
];

impl Nexus {
    pub fn create_room(&mut self, spec: NewRoom) -> Result<String> {
        if spec.members.is_empty() {
            return Err(Error::Invalid("pick at least one AI".into()));
        }
        for id in &spec.members {
            self.agent(id)?;
        }
        let folder = spec.folder.filter(|f| !f.trim().is_empty());
        if let Some(path) = &folder {
            if !std::path::Path::new(path).is_dir() {
                return Err(Error::Invalid(format!("{path} is not a folder")));
            }
        }
        let goal = spec.goal.trim();
        let mut title = spec.title.trim().to_owned();
        if title.is_empty() {
            title = title_from(goal.lines().next().unwrap_or_default());
        }
        if title.is_empty() {
            title = "New chat".into();
        }
        let now = self.now();
        let id = random_hex(6);
        let room = Room {
            id: id.clone(),
            title,
            mode: spec.mode.unwrap_or(self.settings.conversation.default_mode),
            members: spec.members,
            folder,
            created: now,
            brief: String::new(),
            tasks: Vec::new(),
            files: Vec::new(),
            locks: Vec::new(),
            turn: TurnState {
                last_activity: now,
                ..Default::default()
            },
            messages: Vec::new(),
        };
        self.rooms.insert(id.clone(), room);
        self.save(&id)?;
        self.emit(Event::Rooms);
        if !goal.is_empty() {
            self.human_post(&id, goal, None, Vec::new())?;
        }
        Ok(id)
    }

    /// A message from the human always interrupts whoever is talking.
    pub fn human_post(
        &mut self,
        room: &str,
        text: &str,
        reply_to: Option<u64>,
        attachments: Vec<String>,
    ) -> Result<u64> {
        let text = text.trim();
        if text.is_empty() && attachments.is_empty() {
            return Err(Error::Invalid("the message is empty".into()));
        }
        self.drop_floor(room)?;
        let id = self.post(
            room,
            Message {
                author: HUMAN.into(),
                text: text.into(),
                reply_to,
                attachments,
                ..Default::default()
            },
        )?;
        let now = self.now();
        let data = self
            .rooms
            .get_mut(room)
            .ok_or_else(|| Error::NotFound(format!("chat {room}")))?;
        let list = members(&data.members.clone(), &self.agents, &self.presence, now);
        data.turn.waiting = None;
        turns::human_spoke(data, &list, text, now);
        self.grant(room)?;
        self.save(room)?;
        Ok(id)
    }

    pub fn control(&mut self, room: &str, control: Control) -> Result<()> {
        match control {
            Control::Pause => self.room_mut(room)?.turn.paused = true,
            Control::Resume => {
                let now = self.now();
                let turn = &mut self.room_mut(room)?.turn;
                turn.paused = false;
                turn.stopped = false;
                turn.asleep = false;
                turn.last_activity = now;
                turn.floor_since = now;
                self.grant(room)?;
            }
            Control::Stop => {
                self.drop_floor(room)?;
                let turn = &mut self.room_mut(room)?.turn;
                turn.stopped = true;
                turn.waiting = None;
                turn.queue.clear();
                turn.side_owed.clear();
                self.note(room, "Stopped. No AI will reply until you send a message.")?;
            }
            Control::Skip => {
                if let Some(id) = self.room(room)?.turn.floor.clone() {
                    let name = self.agent(&id)?.name.clone();
                    self.note(room, format!("You skipped {name}'s turn."))?;
                    self.finish_turn(room, turns::Ending::Passed)?;
                }
            }
            Control::Give { agent } => {
                self.agent(&agent)?;
                if !self.room(room)?.members.contains(&agent) {
                    return Err(Error::Invalid("that AI is not in this chat".into()));
                }
                self.drop_floor(room)?;
                let now = self.now();
                let turn = &mut self.room_mut(room)?.turn;
                turn.paused = false;
                turn.stopped = false;
                turn.asleep = false;
                turn.queue.retain(|q| q != &agent);
                turn.floor = Some(agent);
                turn.floor_since = now;
                turn.last_activity = now;
                self.begin_turn(room)?;
            }
            Control::Mode { mode } => {
                self.drop_floor(room)?;
                let data = self.room_mut(room)?;
                data.mode = mode;
                data.turn.queue.clear();
                data.turn.side_owed.clear();
            }
        }
        self.save(room)
    }

    pub fn answer_approval(&mut self, room: &str, id: u64, allow: bool) -> Result<()> {
        let message = self
            .room(room)?
            .message(id)
            .ok_or_else(|| Error::NotFound(format!("message {id}")))?;
        let author = message.author.clone();
        let Some(Card::Approval {
            answer: None,
            share_path,
            ..
        }) = message.card.clone()
        else {
            return Err(Error::Invalid("there is nothing to approve here".into()));
        };
        self.edit(room, id, |m| {
            if let Some(Card::Approval { answer, .. }) = &mut m.card {
                *answer = Some(allow);
            }
        })?;
        if let (true, Some(path)) = (allow, share_path) {
            let bytes = fs::read(&path)?;
            let meta = self.add_file(room, &path, &author, &bytes)?;
            self.note(room, format!("Shared {} as file {}.", meta.name, meta.id))?;
        }
        let verdict = if allow { "approved" } else { "declined" };
        self.note(room, format!("The human {verdict} the request in #{id}."))?;
        let now = self.now();
        let turn = &mut self.room_mut(room)?.turn;
        if turn.waiting == Some(id) {
            turn.waiting = None;
            turn.floor_since = now;
            turn.last_activity = now;
        }
        self.grant(room)?;
        self.save(room)
    }

    pub fn react(&mut self, room: &str, id: u64) -> Result<()> {
        self.edit(room, id, |m| m.reactions = u32::from(m.reactions == 0))
    }

    pub fn pin(&mut self, room: &str, id: u64) -> Result<()> {
        self.edit(room, id, |m| m.pinned = !m.pinned)
    }

    pub fn vote(&mut self, room: &str, id: u64, option: usize, voter: &str) -> Result<()> {
        let known = matches!(
            self.room(room)?.message(id).and_then(|m| m.card.as_ref()),
            Some(Card::Vote { options, .. }) if option < options.len()
        );
        if !known {
            return Err(Error::Invalid("that vote option does not exist".into()));
        }
        self.edit(room, id, |m| {
            if let Some(Card::Vote { options, .. }) = &mut m.card {
                for (index, choice) in options.iter_mut().enumerate() {
                    choice.voters.retain(|v| v != voter);
                    if index == option {
                        choice.voters.push(voter.into());
                    }
                }
            }
        })
    }

    /// Copies a chat up to one message into a new chat.
    pub fn fork(&mut self, room: &str, upto: u64) -> Result<String> {
        let mut copy = self.room(room)?.clone();
        let from = self.store.room_dir(room).join("files");
        copy.id = random_hex(6);
        copy.title = format!("{} (fork)", copy.title);
        copy.created = self.now();
        copy.locks.clear();
        copy.turn = TurnState {
            last_activity: copy.created,
            stopped: true,
            ..Default::default()
        };
        copy.messages.retain(|m| m.id <= upto);
        let id = copy.id.clone();
        self.store.save_room(&copy)?;
        for message in &copy.messages {
            self.store.append_message(&id, message)?;
        }
        let to = self.store.room_dir(&id).join("files");
        fs::create_dir_all(&to)?;
        for file in &copy.files {
            fs::copy(from.join(&file.id), to.join(&file.id))?;
        }
        self.rooms.insert(id.clone(), copy);
        self.emit(Event::Rooms);
        Ok(id)
    }

    pub fn delete_room(&mut self, room: &str) -> Result<()> {
        self.room(room)?;
        self.store.delete_room(room)?;
        self.rooms.remove(room);
        self.emit(Event::Rooms);
        Ok(())
    }

    pub fn set_brief(&mut self, room: &str, text: &str) -> Result<()> {
        self.room_mut(room)?.brief = text.chars().take(20_000).collect();
        self.save(room)
    }

    pub fn add_task(&mut self, room: &str, title: &str, owner: Option<String>) -> Result<u64> {
        let title = title.trim();
        if title.is_empty() {
            return Err(Error::Invalid("the task needs a title".into()));
        }
        let data = self.room_mut(room)?;
        let id = data.tasks.iter().map(|t| t.id).max().unwrap_or(0) + 1;
        data.tasks.push(Task {
            id,
            title: title.chars().take(200).collect(),
            owner,
            state: TaskState::Todo,
        });
        self.save(room)?;
        Ok(id)
    }

    pub fn set_task(&mut self, room: &str, id: u64, state: Option<TaskState>) -> Result<()> {
        let data = self.room_mut(room)?;
        let index = data
            .tasks
            .iter()
            .position(|t| t.id == id)
            .ok_or_else(|| Error::NotFound(format!("task {id}")))?;
        match state {
            Some(state) => data.tasks[index].state = state,
            None => {
                data.tasks.remove(index);
            }
        }
        self.save(room)
    }

    /// Stores a file in the chat and returns its details.
    pub fn add_file(&mut self, room: &str, name: &str, by: &str, bytes: &[u8]) -> Result<FileMeta> {
        let limit = self.settings.files.max_upload_mb * 1024 * 1024;
        if bytes.len() as u64 > limit {
            return Err(Error::Invalid(format!(
                "the file is larger than {} MB",
                self.settings.files.max_upload_mb
            )));
        }
        let name = files::safe_name(name);
        let meta = FileMeta {
            id: random_hex(5),
            mime: files::mime_for(&name).into(),
            size: bytes.len() as u64,
            by: by.into(),
            name,
        };
        self.room(room)?;
        let dir = self.store.room_dir(room).join("files");
        fs::create_dir_all(&dir)?;
        fs::write(dir.join(&meta.id), bytes)?;
        self.room_mut(room)?.files.push(meta.clone());
        self.save(room)?;
        Ok(meta)
    }

    pub fn file_bytes(&self, room: &str, id: &str) -> Result<(FileMeta, Vec<u8>)> {
        let meta = self
            .room(room)?
            .file(id)
            .ok_or_else(|| Error::NotFound(format!("file {id}")))?
            .clone();
        let bytes = fs::read(self.store.room_dir(room).join("files").join(&meta.id))?;
        Ok((meta, bytes))
    }

    pub fn diff(&self, room: &str, id: u64) -> Result<Vec<(&'static str, String)>> {
        match self.room(room)?.message(id).and_then(|m| m.card.as_ref()) {
            Some(Card::Changes { files, .. }) => Ok(files
                .iter()
                .flat_map(|f| workspace::diff_lines(f, &self.blobs(room)))
                .collect()),
            _ => Err(Error::Invalid("that message has no file changes".into())),
        }
    }

    /// Puts changed files back. Returns the paths that were left alone.
    pub fn undo(&mut self, room: &str, id: u64) -> Result<Vec<String>> {
        let data = self.room(room)?;
        let folder = data
            .folder
            .clone()
            .ok_or_else(|| Error::Invalid("this chat has no project folder".into()))?;
        let Some(Card::Changes {
            files,
            undone: false,
        }) = data.message(id).and_then(|m| m.card.clone())
        else {
            return Err(Error::Invalid("there is nothing to undo here".into()));
        };
        let skipped = workspace::undo(folder.as_ref(), &self.blobs(room), &files)?;
        self.edit(room, id, |m| {
            if let Some(Card::Changes { undone, .. }) = &mut m.card {
                *undone = true;
            }
        })?;
        let note = if skipped.is_empty() {
            format!("You undid the changes in #{id}.")
        } else {
            format!(
                "You undid #{id}. These changed again afterwards and were left alone: {}",
                skipped.join(", ")
            )
        };
        self.note(room, note)?;
        Ok(skipped)
    }

    pub fn add_agent(&mut self, spec: AgentSpec) -> Result<Agent> {
        let name = self.check_name(&spec.name, None)?;
        let color = if spec.color.is_empty() {
            COLORS[self.agents.len() % COLORS.len()].into()
        } else {
            spec.color
        };
        let agent = Agent {
            id: random_hex(4),
            name,
            color,
            kind: spec.kind,
            client: spec.client,
            role: spec.role,
            persona: spec.persona,
            token: new_token(),
        };
        self.agents.push(agent.clone());
        self.save_agents()?;
        Ok(agent)
    }

    pub fn update_agent(&mut self, id: &str, spec: AgentSpec) -> Result<()> {
        let name = self.check_name(&spec.name, Some(id))?;
        let agent = self.agent_mut(id)?;
        agent.name = name;
        if !spec.color.is_empty() {
            agent.color = spec.color;
        }
        agent.kind = spec.kind;
        agent.client = spec.client;
        agent.role = spec.role;
        agent.persona = spec.persona;
        self.save_agents()
    }

    pub fn remove_agent(&mut self, id: &str) -> Result<()> {
        self.agent(id)?;
        let ids: Vec<String> = self.rooms.keys().cloned().collect();
        for room in ids {
            if !self.room(&room)?.members.iter().any(|m| m == id) {
                continue;
            }
            if self.room(&room)?.turn.floor.as_deref() == Some(id) {
                self.drop_floor(&room)?;
            }
            let data = self.room_mut(&room)?;
            data.members.retain(|m| m != id);
            data.turn.queue.retain(|m| m != id);
            data.turn.side_owed.retain(|m| m != id);
            self.save(&room)?;
        }
        self.agents.retain(|a| a.id != id);
        self.presence.remove(id);
        self.save_agents()
    }

    /// Issues a new token. The old one stops working at once.
    pub fn new_token(&mut self, id: &str) -> Result<String> {
        let token = new_token();
        self.agent_mut(id)?.token = token.clone();
        self.save_agents()?;
        Ok(token)
    }

    pub fn revoke_all(&mut self) -> Result<()> {
        for agent in &mut self.agents {
            agent.token = new_token();
        }
        self.presence.clear();
        self.save_agents()
    }

    pub fn set_settings(&mut self, mut settings: Settings) -> Result<()> {
        settings.clamp();
        self.store.save_settings(&settings)?;
        self.settings = settings;
        self.emit(Event::Settings);
        Ok(())
    }

    /// Recreates a chat from an exported JSON file. Members that do not exist
    /// here are dropped, and attached files are not included.
    pub fn import_room(&mut self, json: &str) -> Result<String> {
        #[derive(Deserialize)]
        struct Exported {
            room: Room,
            messages: Vec<Message>,
        }
        let Exported {
            mut room,
            mut messages,
        } = serde_json::from_str(json)?;
        // A file from elsewhere must not carry actions: approval and change
        // cards name paths on this computer.
        for message in &mut messages {
            if !matches!(message.card, Some(Card::Vote { .. })) {
                message.card = None;
            }
        }
        room.id = random_hex(6);
        room.members
            .retain(|m| self.agents.iter().any(|a| &a.id == m));
        room.files.clear();
        room.locks.clear();
        room.folder = None;
        room.turn = TurnState {
            last_activity: self.now(),
            stopped: true,
            ..Default::default()
        };
        let id = room.id.clone();
        self.store.save_room(&room)?;
        for message in &messages {
            self.store.append_message(&id, message)?;
        }
        room.messages = messages;
        self.rooms.insert(id.clone(), room);
        self.emit(Event::Rooms);
        Ok(id)
    }

    pub fn export_markdown(&self, room: &str) -> Result<String> {
        let data = self.room(room)?;
        let mut out = format!("# {}\n\n", data.title);
        for m in &data.messages {
            let who = match m.author.as_str() {
                HUMAN => "You",
                SYSTEM => "Nexus",
                id => self.agent(id).map_or("Removed AI", |a| a.name.as_str()),
            };
            out.push_str(&format!("**{who}:** {}\n\n", m.text));
        }
        Ok(out)
    }

    fn agent_mut(&mut self, id: &str) -> Result<&mut Agent> {
        self.agents
            .iter_mut()
            .find(|a| a.id == id)
            .ok_or_else(|| Error::NotFound(format!("AI {id}")))
    }

    fn check_name(&self, name: &str, except: Option<&str>) -> Result<String> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 32 || name.contains('@') {
            return Err(Error::Invalid(
                "give the AI a name of up to 32 characters, without @".into(),
            ));
        }
        let taken = name.eq_ignore_ascii_case("you")
            || self
                .agents
                .iter()
                .any(|a| Some(a.id.as_str()) != except && a.name.eq_ignore_ascii_case(name));
        if taken {
            return Err(Error::Invalid(format!("the name {name} is already used")));
        }
        Ok(name.into())
    }

    fn save_agents(&mut self) -> Result<()> {
        self.store.save_agents(&self.agents)?;
        self.emit(Event::Agents);
        Ok(())
    }
}

/// A chat title from the first line of the goal, cut between words.
fn title_from(line: &str) -> String {
    const MAX: usize = 48;
    if line.chars().count() <= MAX {
        return line.to_owned();
    }
    let cut: String = line.chars().take(MAX).collect();
    let words = cut.rfind(' ').map_or(cut.as_str(), |end| &cut[..end]);
    format!("{}…", words.trim_end_matches([' ', ',', '.', ':', ';']))
}

fn new_token() -> String {
    format!("nx_{}", random_hex(24))
}
