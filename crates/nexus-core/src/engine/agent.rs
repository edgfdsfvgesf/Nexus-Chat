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

//! What a connected AI can do. Every method takes the AI's own id, which the
//! caller has already proven with its token.

use super::{
    text::{REMINDER, THINKING},
    Event, Nexus,
};
use crate::model::{Card, FileMeta, Lock, Message, Mode, TaskState, VoteOption};
use crate::turns::Ending;
use crate::{files, Error, Result};
use std::path::PathBuf;

/// How much history a newcomer is shown.
const HISTORY: usize = 20;
/// Characters returned by one `read_file` call.
const CHUNK: usize = 20_000;

/// The answer to "is there anything for me?".
pub enum Poll {
    /// Return this to the AI now.
    Ready(String),
    /// Nothing yet. If the wait runs out, return this.
    Wait(String),
}

impl Nexus {
    /// Records a tool call, for presence, the usage meter and the connection test.
    pub fn touch(&mut self, agent: &str, tool: &str) {
        let now = self.now();
        let p = self.presence.entry(agent.into()).or_default();
        let was_away = now.saturating_sub(p.last_seen) > super::PRESENT_MS;
        p.last_seen = now;
        p.calls.retain(|t| now.saturating_sub(*t) < 3_600_000);
        p.calls.push(now);
        let first_use = !p.used.iter().any(|u| u == tool);
        if first_use {
            p.used.push(tool.into());
        }
        if was_away || first_use {
            self.emit(Event::Agents);
        }
    }

    /// Marks a long poll as open or closed, so a waiting AI counts as present.
    pub fn set_polling(&mut self, agent: &str, open: bool) {
        let now = self.now();
        let p = self.presence.entry(agent.into()).or_default();
        p.polling = if open {
            p.polling + 1
        } else {
            p.polling.saturating_sub(1)
        };
        p.last_seen = now;
    }

    /// The chat this AI belongs in: the one the human wrote to last.
    pub fn current_room(&self, agent: &str) -> Option<String> {
        self.rooms
            .values()
            .filter(|r| r.members.iter().any(|m| m == agent))
            .max_by_key(|r| (r.turn.last_human, r.created))
            .map(|r| r.id.clone())
    }

    fn resolve(&self, agent: &str, room: Option<&str>) -> Result<String> {
        let id = match room {
            Some(id) => id.to_owned(),
            None => self
                .presence
                .get(agent)
                .and_then(|p| p.bound.clone())
                .filter(|id| self.rooms.contains_key(id))
                .or_else(|| self.current_room(agent))
                .ok_or_else(|| {
                    Error::NotFound("a chat for you (the human has not added you to one)".into())
                })?,
        };
        if self.room(&id)?.members.iter().any(|m| m == agent) {
            Ok(id)
        } else {
            Err(Error::Denied("you are not a member of that chat".into()))
        }
    }

    pub fn join(&mut self, agent: &str, room: Option<&str>) -> Result<String> {
        let id = match room {
            Some(id) => self.resolve(agent, Some(id))?,
            None => self.current_room(agent).ok_or_else(|| {
                Error::NotFound("a chat for you (the human has not added you to one)".into())
            })?,
        };
        self.grant(&id)?;
        let data = self.room(&id)?;
        let visible: Vec<&Message> = data
            .messages
            .iter()
            .filter(|m| m.private_to.as_deref().is_none_or(|p| p == agent))
            .collect();
        let history: Vec<String> = visible[visible.len().saturating_sub(HISTORY)..]
            .iter()
            .map(|m| self.line(data, m))
            .collect();
        let briefing = self.briefing(data, agent, &history);
        let last = data.messages.last().map_or(0, |m| m.id);
        let p = self.presence.entry(agent.into()).or_default();
        p.bound = Some(id.clone());
        p.cursor.insert(id, last);
        p.told_halt = None;
        Ok(briefing)
    }

    /// New messages for this AI since it last looked.
    fn deliver(&mut self, agent: &str, room: &str) -> Result<String> {
        let seen = self
            .presence
            .get(agent)
            .and_then(|p| p.cursor.get(room).copied())
            .unwrap_or(0);
        let data = self.room(room)?;
        let lines: Vec<String> = data
            .messages
            .iter()
            .filter(|m| m.id > seen && m.author != agent)
            .filter(|m| m.private_to.as_deref().is_none_or(|p| p == agent))
            .map(|m| self.line(data, m))
            .collect();
        let skipped = lines.len().saturating_sub(HISTORY * 2);
        let mut out = lines[skipped..].join("\n");
        if skipped > 0 {
            out = format!("({skipped} earlier messages left out; use read_messages)\n{out}");
        }
        let last = data.messages.last().map_or(0, |m| m.id);
        self.presence
            .entry(agent.into())
            .or_default()
            .cursor
            .insert(room.into(), last);
        Ok(out)
    }

    pub fn poll(&mut self, agent: &str) -> Result<Poll> {
        let Some(current) = self.current_room(agent) else {
            return Ok(Poll::Wait(
                "No chat yet. next_step: call wait_for_turn again.".into(),
            ));
        };
        let bound = self.presence.get(agent).and_then(|p| p.bound.clone());
        if bound.as_deref() != Some(current.as_str()) {
            return Ok(Poll::Ready(self.join(agent, Some(&current))?));
        }
        let turn = &self.room(&current)?.turn;
        if turn.stopped || turn.asleep {
            let mark = (current.clone(), turn.last_human);
            let why = if turn.stopped {
                "The human stopped this chat."
            } else {
                "This chat is asleep because it has been quiet."
            };
            if self.settings.conversation.stay_parked {
                // Keep the AI waiting here, so a chat started later finds it.
                return Ok(Poll::Wait(format!(
                    "{why} next_step: keep calling wait_for_turn. A new chat or a message from the human will reach you here."
                )));
            }
            let p = self.presence.entry(agent.into()).or_default();
            if p.told_halt.as_ref() == Some(&mark) {
                return Ok(Poll::Wait(format!(
                    "{why} next_step: stop calling wait_for_turn and end your reply."
                )));
            }
            p.told_halt = Some(mark);
            return Ok(Poll::Ready(format!(
                "{why} next_step: stop calling wait_for_turn and end your reply."
            )));
        }
        if turn.paused {
            return Ok(Poll::Wait(
                "The human paused the chat. next_step: call wait_for_turn again.".into(),
            ));
        }
        self.grant(&current)?;
        let data = self.room(&current)?;
        let turn = &data.turn;
        if turn.waiting.is_some() && turn.floor.as_deref() == Some(agent) {
            return Ok(Poll::Wait(
                "Still waiting for the human to approve. next_step: call wait_for_turn again."
                    .into(),
            ));
        }
        let mine =
            turn.floor.as_deref() == Some(agent) || turn.side_owed.iter().any(|a| a == agent);
        if !mine {
            return Ok(Poll::Wait(
                "Not your turn yet. next_step: call wait_for_turn again.".into(),
            ));
        }
        let news = self.deliver(agent, &current)?;
        let data = self.room(&current)?;
        let tasks = self.task_lines(data);
        let mut out = String::from("IT IS YOUR TURN.\n");
        if data.turn.thinking.is_some() {
            out.push_str(THINKING);
        }
        if !news.is_empty() {
            out.push_str(&format!("\nSince you last looked:\n{news}\n"));
        }
        if !data.brief.trim().is_empty() {
            out.push_str(&format!("\nPinned brief:\n{}\n", data.brief.trim()));
        }
        if !tasks.is_empty() {
            out.push_str(&format!("\nOpen tasks:\n{}\n", tasks.join("\n")));
        }
        out.push_str(&format!(
            "\n{REMINDER}\nnext_step: do your part, then call send_message (or pass_turn)."
        ));
        Ok(Poll::Ready(out))
    }

    /// Fails unless this AI holds the floor right now.
    fn need_floor(&mut self, agent: &str, room: &str) -> Result<()> {
        self.grant(room)?;
        let turn = &self.room(room)?.turn;
        if turn.stopped || turn.asleep {
            return Err(Error::Denied(
                "the chat is stopped. Stop calling tools and end your reply".into(),
            ));
        }
        if turn.floor.as_deref() == Some(agent) {
            Ok(())
        } else {
            Err(Error::Denied(
                "it is not your turn. Call wait_for_turn first".into(),
            ))
        }
    }

    pub fn send(
        &mut self,
        agent: &str,
        text: &str,
        to: Option<&str>,
        attachments: Vec<String>,
    ) -> Result<String> {
        let room = self.resolve(agent, None)?;
        let mut text = text.trim().to_owned();
        if text.is_empty() && attachments.is_empty() {
            return Err(Error::Invalid("the message is empty".into()));
        }
        if let Some(name) = to.filter(|n| !n.is_empty()) {
            let tag = format!("@{}", name.trim_start_matches('@'));
            if !text.to_lowercase().contains(&tag.to_lowercase()) {
                text = format!("{tag} {text}");
            }
        }
        for id in &attachments {
            if self.room(&room)?.file(id).is_none() {
                return Err(Error::NotFound(format!("file {id}")));
            }
        }
        let data = self.room(&room)?;
        let round = data.turn.thinking;
        let private = data.mode == Mode::Side || round.is_some();
        if private {
            if !self.room(&room)?.turn.side_owed.iter().any(|a| a == agent) {
                return Err(Error::Denied(
                    "you have already answered. Call wait_for_turn".into(),
                ));
            }
        } else {
            self.need_floor(agent, &room)?;
        }
        let message = Message {
            author: agent.into(),
            text: text.clone(),
            attachments,
            private_to: private.then(|| agent.to_owned()),
            round,
            work: self.work_of(&room, agent),
            ..Default::default()
        };
        let id = self.post(&room, message)?;
        if private {
            self.answered(&room, agent)?;
        } else {
            self.finish_turn(&room, Ending::Spoke(&text))?;
        }
        Ok(format!("Posted as #{id}. next_step: call wait_for_turn."))
    }

    pub fn pass(&mut self, agent: &str) -> Result<String> {
        let room = self.resolve(agent, None)?;
        let data = self.room(&room)?;
        if data.mode == Mode::Side || data.turn.thinking.is_some() {
            self.answered(&room, agent)?;
        } else {
            self.need_floor(agent, &room)?;
            self.finish_turn(&room, Ending::Passed)?;
        }
        Ok("Passed. next_step: call wait_for_turn.".into())
    }

    /// Strikes an AI off the list of those still to answer at once.
    fn answered(&mut self, room: &str, agent: &str) -> Result<()> {
        self.room_mut(room)?.turn.side_owed.retain(|a| a != agent);
        self.reveal_if_in(room)?;
        self.grant(room)?;
        self.save(room)
    }

    /// Allowed on the AI's turn, or right after the message that ended it.
    pub fn done(&mut self, agent: &str, summary: &str) -> Result<String> {
        let room = self.resolve(agent, None)?;
        self.grant(&room)?;
        let turn = &self.room(&room)?.turn;
        let mine = turn.floor.as_deref() == Some(agent);
        let just_spoke = turn.last_speaker.as_deref() == Some(agent);
        if turn.stopped || turn.asleep || !(mine || just_spoke) {
            return Err(Error::Denied(
                "it is not your turn. Call wait_for_turn first".into(),
            ));
        }
        if mine && !summary.trim().is_empty() {
            let work = self.work_of(&room, agent);
            self.post(
                &room,
                Message {
                    author: agent.into(),
                    text: summary.trim().into(),
                    work,
                    ..Default::default()
                },
            )?;
        }
        self.mark_done(&room, agent)?;
        Ok("Recorded. next_step: call wait_for_turn.".into())
    }

    /// The chat an AI is working in, if it is a member of one.
    pub fn agent_room(&self, agent: &str) -> Result<String> {
        self.resolve(agent, None)
    }

    pub fn set_status(&mut self, agent: &str, status: &str) -> Result<String> {
        self.presence.entry(agent.into()).or_default().status = status.chars().take(80).collect();
        self.step(agent, "note", status);
        self.emit(Event::Agents);
        Ok("Status updated.".into())
    }

    pub fn update_message(&mut self, agent: &str, id: u64, text: &str) -> Result<String> {
        let room = self.resolve(agent, None)?;
        let owns = self
            .room(&room)?
            .message(id)
            .is_some_and(|m| m.author == agent);
        if !owns {
            return Err(Error::Denied("you can only edit your own messages".into()));
        }
        self.edit(&room, id, |m| {
            m.text = text.trim().into();
            m.edited = true;
        })?;
        Ok(format!("Updated #{id}."))
    }

    pub fn read_messages(&self, agent: &str, since: u64, limit: usize) -> Result<String> {
        let room = self.resolve(agent, None)?;
        let data = self.room(&room)?;
        let lines: Vec<String> = data
            .messages
            .iter()
            .filter(|m| m.id > since)
            .filter(|m| m.private_to.as_deref().is_none_or(|p| p == agent))
            .map(|m| self.line(data, m))
            .collect();
        let start = lines.len().saturating_sub(limit.clamp(1, 100));
        Ok(if lines.is_empty() {
            "No messages.".into()
        } else {
            lines[start..].join("\n")
        })
    }

    pub fn read_message(&self, agent: &str, id: u64) -> Result<String> {
        let room = self.resolve(agent, None)?;
        self.room(&room)?
            .message(id)
            .filter(|m| m.private_to.as_deref().is_none_or(|p| p == agent))
            .map(|m| m.text.clone())
            .ok_or_else(|| Error::NotFound(format!("message {id}")))
    }

    pub fn share_bytes(&mut self, agent: &str, name: &str, bytes: &[u8]) -> Result<FileMeta> {
        let room = self.resolve(agent, None)?;
        self.add_file(&room, name, agent, bytes)
    }

    /// Shares a file from disk. Inside the project folder it happens at once;
    /// anything else needs the human's say-so.
    pub fn share_path(&mut self, agent: &str, path: &str) -> Result<String> {
        let room = self.resolve(agent, None)?;
        let folder = self.room(&room)?.folder.clone().map(PathBuf::from);
        let inside = folder
            .as_deref()
            .and_then(|root| files::resolve_within(root, path).ok());
        if let Some(full) = inside.filter(|p| !files::looks_private(&p.to_string_lossy())) {
            let meta = self.add_file(&room, path, agent, &std::fs::read(full)?)?;
            return Ok(format!(
                "Shared as file {}. Attach it with send_message attachments [\"{}\"].",
                meta.id, meta.id
            ));
        }
        if !self.settings.files.ask_outside {
            return Err(Error::Denied(
                "only files inside the project folder can be shared".into(),
            ));
        }
        let full = std::path::Path::new(path);
        if !full.is_absolute() || !full.is_file() {
            return Err(Error::NotFound(format!(
                "file {path} (use a full path, or a path inside the project folder)"
            )));
        }
        let why = if files::looks_private(path) {
            "Share a file that may hold passwords or keys"
        } else if folder.is_some() {
            "Share a file from outside the project folder"
        } else {
            "Share a file from your computer"
        };
        self.ask(agent, why, path, Some(path.to_owned()), false)
    }

    pub fn list_files(&self, agent: &str) -> Result<String> {
        let room = self.resolve(agent, None)?;
        let data = self.room(&room)?;
        if data.files.is_empty() {
            return Ok("No files have been shared.".into());
        }
        Ok(data
            .files
            .iter()
            .map(|f| format!("{} \"{}\" {} {} bytes", f.id, f.name, f.mime, f.size))
            .collect::<Vec<_>>()
            .join("\n"))
    }

    pub fn read_file(&self, agent: &str, id: &str, offset: usize) -> Result<String> {
        let room = self.resolve(agent, None)?;
        let (meta, bytes) = self.file_bytes(&room, id)?;
        if files::is_viewable_image(&meta.mime) {
            return Ok("This is an image. Use view_image.".into());
        }
        let Ok(text) = String::from_utf8(bytes) else {
            return Ok(format!(
                "{} is a binary file ({} bytes), so it cannot be read as text.",
                meta.name, meta.size
            ));
        };
        let total = text.chars().count();
        let chunk: String = text.chars().skip(offset).take(CHUNK).collect();
        let end = offset + chunk.chars().count();
        Ok(if end < total {
            format!("{chunk}\n\n(characters {offset}-{end} of {total}. Call read_file with offset {end} for more.)")
        } else {
            chunk
        })
    }

    pub fn image(&self, agent: &str, id: &str) -> Result<(FileMeta, Vec<u8>)> {
        let room = self.resolve(agent, None)?;
        let (meta, bytes) = self.file_bytes(&room, id)?;
        if !files::is_viewable_image(&meta.mime) {
            return Err(Error::Invalid(format!(
                "{} is not a PNG, JPEG, GIF or WebP image",
                meta.name
            )));
        }
        if bytes.len() > 5 * 1024 * 1024 {
            return Err(Error::Invalid(
                "the image is too large to view (over 5 MB)".into(),
            ));
        }
        Ok((meta, bytes))
    }

    pub fn lock(&mut self, agent: &str, paths: &[String], reason: &str) -> Result<String> {
        if !self.settings.files.locks {
            return Ok("File locks are turned off.".into());
        }
        let room = self.resolve(agent, None)?;
        self.need_floor(agent, &room)?;
        let wanted: Vec<String> = paths
            .iter()
            .map(|p| files::relative(p))
            .collect::<Result<_>>()?;
        let overlaps = |a: &str, b: &str| {
            a == b || a.starts_with(&format!("{b}/")) || b.starts_with(&format!("{a}/"))
        };
        let data = self.room(&room)?;
        for path in &wanted {
            if let Some(lock) = data
                .locks
                .iter()
                .find(|l| l.owner != agent && overlaps(&l.path, path))
            {
                let owner = self
                    .agent(&lock.owner)
                    .map_or("another AI", |a| a.name.as_str());
                return Err(Error::Denied(format!(
                    "{path} is locked by {owner} ({})",
                    lock.reason
                )));
            }
        }
        let data = self.room_mut(&room)?;
        for path in &wanted {
            data.locks
                .retain(|l| !(l.owner == agent && &l.path == path));
            data.locks.push(Lock {
                path: path.clone(),
                owner: agent.into(),
                reason: reason.chars().take(120).collect(),
            });
        }
        self.save(&room)?;
        Ok(format!(
            "Locked {}. Locks end with your turn.",
            wanted.join(", ")
        ))
    }

    pub fn unlock(&mut self, agent: &str) -> Result<String> {
        let room = self.resolve(agent, None)?;
        self.room_mut(&room)?.locks.retain(|l| l.owner != agent);
        self.save(&room)?;
        Ok("Your locks are released.".into())
    }

    pub fn agent_add_task(&mut self, agent: &str, title: &str, claim: bool) -> Result<String> {
        let room = self.resolve(agent, None)?;
        let owner = claim.then(|| agent.to_owned());
        let id = self.add_task(&room, title, owner)?;
        Ok(format!("Added task {id}."))
    }

    pub fn agent_update_task(
        &mut self,
        agent: &str,
        id: u64,
        state: Option<TaskState>,
        claim: bool,
    ) -> Result<String> {
        let room = self.resolve(agent, None)?;
        let data = self.room(&room)?;
        let task = data
            .tasks
            .iter()
            .find(|t| t.id == id)
            .ok_or_else(|| Error::NotFound(format!("task {id}")))?;
        if let Some(owner) = task.owner.as_ref().filter(|o| claim && *o != agent) {
            let name = self
                .agent(owner)
                .map_or("someone else", |a| a.name.as_str());
            return Err(Error::Denied(format!("task {id} belongs to {name}")));
        }
        let data = self.room_mut(&room)?;
        let mut finished = false;
        if let Some(task) = data.tasks.iter_mut().find(|t| t.id == id) {
            if claim {
                task.owner = Some(agent.into());
            }
            if let Some(state) = state {
                finished = state == TaskState::Done && task.state != TaskState::Done;
                task.state = state;
            }
        }
        if finished {
            self.task_finished(&room, id)?;
        }
        self.save(&room)?;
        Ok(format!("Task {id} updated."))
    }

    pub fn update_brief(&mut self, agent: &str, text: &str) -> Result<String> {
        let room = self.resolve(agent, None)?;
        self.need_floor(agent, &room)?;
        self.set_brief(&room, text)?;
        Ok("The pinned brief is updated.".into())
    }

    pub fn start_vote(
        &mut self,
        agent: &str,
        question: &str,
        options: Vec<String>,
    ) -> Result<String> {
        let room = self.resolve(agent, None)?;
        self.need_floor(agent, &room)?;
        if !(2..=6).contains(&options.len()) {
            return Err(Error::Invalid("give between 2 and 6 options".into()));
        }
        let card = Card::Vote {
            question: question.into(),
            options: options
                .into_iter()
                .map(|label| VoteOption {
                    label,
                    voters: Vec::new(),
                })
                .collect(),
        };
        let id = self.post(
            &room,
            Message {
                author: agent.into(),
                text: question.into(),
                card: Some(card),
                ..Default::default()
            },
        )?;
        Ok(format!("Vote #{id} is open. It is still your turn."))
    }

    pub fn cast_vote(&mut self, agent: &str, id: u64, option: usize) -> Result<String> {
        let room = self.resolve(agent, None)?;
        self.vote(&room, id, option, agent)?;
        Ok("Vote counted.".into())
    }

    fn ask(
        &mut self,
        agent: &str,
        action: &str,
        detail: &str,
        share_path: Option<String>,
        grants_edits: bool,
    ) -> Result<String> {
        let room = self.resolve(agent, None)?;
        self.need_floor(agent, &room)?;
        let name = self.agent(agent)?.name.clone();
        let id = self.post(
            &room,
            Message {
                author: agent.into(),
                text: format!("Needs your approval: {action}"),
                card: Some(Card::Approval {
                    action: action.into(),
                    detail: detail.into(),
                    answer: None,
                    share_path,
                    grants_edits,
                }),
                ..Default::default()
            },
        )?;
        self.room_mut(&room)?.turn.waiting = Some(id);
        self.save(&room)?;
        if self.settings.notifications.approval {
            self.emit(Event::Notify {
                kind: "approval",
                body: format!("{name} needs your approval"),
            });
        }
        Ok("Asked the human. next_step: call wait_for_turn and do not proceed until it is approved.".into())
    }

    pub fn request_approval(&mut self, agent: &str, action: &str, detail: &str) -> Result<String> {
        self.ask(agent, action, detail, None, false)
    }

    /// The chat where this AI is expected to act now.
    pub fn turn_of(&self, agent: &str) -> Option<String> {
        let id = self.current_room(agent)?;
        let data = self.rooms.get(&id)?;
        let turn = &data.turn;
        if turn.stopped || turn.asleep || turn.paused {
            return None;
        }
        let mine =
            turn.floor.as_deref() == Some(agent) || turn.side_owed.iter().any(|a| a == agent);
        mine.then_some(id)
    }

    /// Keeps a turn from timing out while a model is still thinking.
    pub fn still_here(&mut self, agent: &str) {
        let now = self.now();
        self.presence.entry(agent.into()).or_default().last_seen = now;
    }

    /// Says why a model could not take its turn, and moves on.
    pub fn model_failed(&mut self, agent: &str, reason: &str) -> Result<()> {
        let room = self.resolve(agent, None)?;
        let name = self.agent(agent)?.name.clone();
        self.note(&room, format!("{name} could not reply: {reason}"))?;
        self.pass(agent)?;
        Ok(())
    }

    /// Whether an AI that Nexus runs may change files in its chat's project.
    pub fn may_edit(&self, agent: &str) -> Result<bool> {
        let room = self.resolve(agent, None)?;
        Ok(self.room(&room)?.editors.iter().any(|e| e == agent))
    }

    /// Asks the human once per chat before an AI that Nexus runs edits files.
    pub fn request_editing(&mut self, agent: &str, first: &str) -> Result<()> {
        let detail = format!("First change: {first}. You can undo any turn's changes.");
        self.ask(
            agent,
            "Edit files in the project folder",
            &detail,
            None,
            true,
        )?;
        Ok(())
    }
}
