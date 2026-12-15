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
    Agent, Budget, Card, FileMeta, Kind, Message, Mode, ModelLink, Role, Room, Task, TaskState,
    TurnState, HUMAN, SYSTEM,
};
use crate::settings::Settings;
use crate::{files, project, random_hex, turns, workspace, Error, Result};
use serde::Deserialize;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct NewRoom {
    pub title: String,
    pub mode: Option<Mode>,
    pub members: Vec<String>,
    pub folder: Option<String>,
    pub goal: String,
    /// Left out to use the setting.
    pub together: Option<bool>,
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
    /// Left out to keep the picture there is; empty to take it away.
    pub picture: Option<String>,
    pub model: Option<ModelLink>,
    /// Left out to keep the limits there are.
    pub budget: Option<Budget>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "action", rename_all = "lowercase")]
pub enum Control {
    Pause,
    Resume,
    Stop,
    Skip,
    Give {
        agent: String,
    },
    Mode {
        mode: Mode,
    },
    /// Has another AI check what `of` last did.
    Review {
        of: String,
        by: Option<String>,
    },
}

/// Said once in a chat that was started without a goal. Both the human and the
/// AIs read it.
const NO_GOAL: &str = "No goal was given yet. This is a Nexus group chat: the human and the AIs \
in it work on a project together, taking turns. AIs, take one short turn each. Say in a sentence who \
you are and what you are good at. If there is a project folder, look through it first and suggest two \
or three things worth doing. Ask the human what they want, and change nothing until they answer. If \
another AI has already asked, pass your turn.";

fn check_model(kind: Kind, model: Option<ModelLink>) -> Result<Option<ModelLink>> {
    if kind != Kind::Model {
        return Ok(None);
    }
    let link = model.unwrap_or_default();
    let url = link.url.trim().trim_end_matches('/').to_owned();
    let name = link.name.trim().to_owned();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err(Error::Invalid(
            "the server address must start with http:// or https://".into(),
        ));
    }
    if name.is_empty() {
        return Err(Error::Invalid("choose a model".into()));
    }
    Ok(Some(ModelLink { url, name }))
}

/// Nonsense from a hand-edited request counts as no limit.
fn check_budget(mut budget: Budget) -> Budget {
    for value in [
        &mut budget.dollars,
        &mut budget.price_in,
        &mut budget.price_out,
    ] {
        if !value.is_finite() || *value < 0.0 {
            *value = 0.0;
        }
    }
    budget
}

/// Enough for a 128 pixel square, and small enough to send with every state.
const PICTURE_LIMIT: usize = 96 * 1024;

/// Only an inline bitmap gets through: nothing that could run, or be fetched.
fn check_picture(picture: String) -> Result<String> {
    if picture.is_empty() {
        return Ok(picture);
    }
    let data = ["png", "jpeg", "webp"]
        .iter()
        .find_map(|kind| picture.strip_prefix(&format!("data:image/{kind};base64,")));
    let plain = data.is_some_and(|d| {
        d.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b))
    });
    if !plain || picture.len() > PICTURE_LIMIT {
        return Err(Error::Invalid("that picture cannot be used".into()));
    }
    Ok(picture)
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
            editors: Vec::new(),
            review: false,
            together: spec
                .together
                .unwrap_or(self.settings.conversation.think_together),
            branches: false,
            checkpoint: None,
        };
        self.rooms.insert(id.clone(), room);
        self.save(&id)?;
        self.emit(Event::Rooms);
        if goal.is_empty() {
            self.open_without_goal(&id)?;
        } else {
            self.human_post(&id, goal, None, Vec::new())?;
        }
        Ok(id)
    }

    /// With no goal the AIs would sit in silence, not knowing where they are.
    /// Nexus says so in the chat and gives each of them a turn to ask.
    fn open_without_goal(&mut self, room: &str) -> Result<()> {
        self.note(room, NO_GOAL)?;
        let now = self.now();
        let data = self
            .rooms
            .get_mut(room)
            .ok_or_else(|| Error::NotFound(format!("chat {room}")))?;
        let list = members(&data.members.clone(), &self.agents, &self.presence, now);
        turns::human_spoke(data, &list, "", now);
        self.save(room)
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
        // Takes still hidden from a round this message cuts short.
        self.reveal(room, false)?;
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
        self.start_thinking(room, id, text)?;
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
                self.reveal(room, false)?;
                let turn = &mut self.room_mut(room)?.turn;
                let already = turn.stopped;
                turn.stopped = true;
                turn.waiting = None;
                turn.queue.clear();
                turn.side_owed.clear();
                if !already {
                    self.note(room, "Stopped. No AI will reply until you send a message.")?;
                }
            }
            Control::Skip => {
                if self.room(room)?.turn.thinking.is_some() {
                    self.reveal(room, true)?;
                    self.grant(room)?;
                } else if let Some(id) = self.room(room)?.turn.floor.clone() {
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
                self.reveal(room, true)?;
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
                self.reveal(room, false)?;
                let data = self.room_mut(room)?;
                data.mode = mode;
                data.turn.queue.clear();
                data.turn.side_owed.clear();
                data.turn.review = None;
            }
            Control::Review { of, by } => self.ask_review(room, &of, by)?,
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
            grants_edits,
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
            self.post(
                room,
                Message {
                    author: SYSTEM.into(),
                    text: format!("Shared {}.", meta.name),
                    attachments: vec![meta.id],
                    ..Default::default()
                },
            )?;
        }
        if allow && grants_edits {
            let editors = &mut self.room_mut(room)?.editors;
            if !editors.contains(&author) {
                editors.push(author.clone());
            }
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
        let finished = state == Some(TaskState::Done) && data.tasks[index].state != TaskState::Done;
        match state {
            Some(state) => data.tasks[index].state = state,
            None => {
                data.tasks.remove(index);
            }
        }
        if finished {
            self.task_finished(room, id)?;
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

    /// Where a shared file is kept, for reading it a piece at a time.
    pub fn file_path(&self, room: &str, id: &str) -> Result<(FileMeta, PathBuf)> {
        let meta = self
            .room(room)?
            .file(id)
            .ok_or_else(|| Error::NotFound(format!("file {id}")))?
            .clone();
        let path = self.store.room_dir(room).join("files").join(&meta.id);
        Ok((meta, path))
    }

    pub fn project_entries(&self, room: &str, path: &str) -> Result<Vec<project::Entry>> {
        project::entries(&self.project_root(room)?, path)
    }

    pub fn project_file(&self, room: &str, path: &str) -> Result<PathBuf> {
        project::locate(&self.project_root(room)?, path)
    }

    fn project_root(&self, room: &str) -> Result<PathBuf> {
        self.room(room)?
            .folder
            .clone()
            .map(PathBuf::from)
            .ok_or_else(|| Error::Invalid("this chat has no project folder".into()))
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
            picture: check_picture(spec.picture.unwrap_or_default())?,
            kind: spec.kind,
            client: spec.client,
            role: spec.role,
            persona: spec.persona,
            model: check_model(spec.kind, spec.model)?,
            token: new_token(),
            budget: check_budget(spec.budget.unwrap_or_default()),
        };
        self.agents.push(agent.clone());
        self.save_agents()?;
        Ok(agent)
    }

    pub fn update_agent(&mut self, id: &str, spec: AgentSpec) -> Result<()> {
        let name = self.check_name(&spec.name, Some(id))?;
        let picture = spec.picture.map(check_picture).transpose()?;
        let model = check_model(spec.kind, spec.model)?;
        let agent = self.agent_mut(id)?;
        if let Some(picture) = picture {
            agent.picture = picture;
        }
        agent.name = name;
        if !spec.color.is_empty() {
            agent.color = spec.color;
        }
        agent.kind = spec.kind;
        agent.client = spec.client;
        agent.role = spec.role;
        agent.persona = spec.persona;
        agent.model = model;
        if let Some(budget) = spec.budget {
            agent.budget = check_budget(budget);
        }
        self.save_agents()
    }

    pub fn remove_agent(&mut self, id: &str) -> Result<()> {
        self.agent(id)?;
        let ids: Vec<String> = self.rooms.keys().cloned().collect();
        for room in ids {
            if !self.room(&room)?.members.iter().any(|m| m == id) {
                continue;
            }
            self.leave(&room, id)?;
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
