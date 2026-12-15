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

//! Changing who is in a chat, reviews between AIs, saved teams, token counts
//! and task branches.

use super::{members, Event, Nexus};
use crate::model::{Checkpoint, Mode, Review, Role, Team};
use crate::turns;
use crate::usage::{month_of, Usage};
use crate::{git, random_hex, Error, Result};
use serde::Deserialize;
use std::path::Path;

/// What the human can change about a chat that has started. Anything left out
/// stays as it is.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct RoomChange {
    pub title: Option<String>,
    pub members: Option<Vec<String>>,
    /// Only for a chat that has no folder yet, so that earlier change records
    /// keep pointing at the files they describe.
    pub folder: Option<String>,
    pub review: Option<bool>,
    pub branches: Option<bool>,
    pub together: Option<bool>,
}

const TITLE_LIMIT: usize = 80;

impl Nexus {
    pub fn change_room(&mut self, room: &str, change: RoomChange) -> Result<()> {
        // Everything is checked before anything changes.
        let data = self.room(room)?;
        let title = match change.title {
            Some(title) => {
                let title: String = title.trim().chars().take(TITLE_LIMIT).collect();
                if title.is_empty() {
                    return Err(Error::Invalid("the chat needs a name".into()));
                }
                Some(title)
            }
            None => None,
        };
        let wanted = match change.members {
            Some(ids) => {
                let mut wanted: Vec<String> = Vec::new();
                for id in ids {
                    self.agent(&id)?;
                    if !wanted.contains(&id) {
                        wanted.push(id);
                    }
                }
                if wanted.is_empty() {
                    return Err(Error::Invalid("a chat needs at least one AI".into()));
                }
                Some(wanted)
            }
            None => None,
        };
        let folder = match change.folder.filter(|f| !f.trim().is_empty()) {
            Some(path) => {
                if data.folder.is_some() {
                    return Err(Error::Invalid("this chat already has a folder".into()));
                }
                if !Path::new(&path).is_dir() {
                    return Err(Error::Invalid(format!("{path} is not a folder")));
                }
                Some(path)
            }
            None => None,
        };
        if change.branches == Some(true) {
            let project = folder.as_ref().or(data.folder.as_ref());
            if !project.is_some_and(|f| git::is_repository(Path::new(f))) {
                return Err(Error::Invalid(
                    "task branches need a project folder that is a git repository".into(),
                ));
            }
        }

        let data = self.room_mut(room)?;
        if let Some(title) = title {
            data.title = title;
        }
        if let Some(folder) = folder {
            data.folder = Some(folder);
        }
        if let Some(review) = change.review {
            data.review = review;
            if !review {
                data.turn.review = None;
            }
        }
        if let Some(branches) = change.branches {
            data.branches = branches;
        }
        if let Some(together) = change.together {
            data.together = together;
        }
        if change.together == Some(false) {
            self.reveal(room, true)?;
        }
        if let Some(wanted) = wanted {
            self.set_members(room, wanted)?;
        }
        self.save(room)?;
        self.emit(Event::Rooms);
        Ok(())
    }

    fn set_members(&mut self, room: &str, wanted: Vec<String>) -> Result<()> {
        let before = self.room(room)?.members.clone();
        for id in before.iter().filter(|id| !wanted.contains(id)) {
            let name = self.agent(id).map_or("An AI".into(), |a| a.name.clone());
            self.leave(room, id)?;
            self.note(room, format!("{name} left the chat."))?;
        }
        self.reveal_if_in(room)?;
        for id in wanted.iter().filter(|id| !before.contains(id)) {
            let name = self.agent(id)?.name.clone();
            let data = self.room_mut(room)?;
            data.members.push(id.clone());
            // Joins the round that is going on.
            if data.mode == Mode::Free && !data.turn.queue.is_empty() {
                data.turn.queue.push(id.clone());
            }
            self.note(room, format!("{name} joined the chat."))?;
        }
        self.grant(room)
    }

    /// After a human message in a chat set to think together: everyone answers
    /// at once, without seeing each other, before anyone takes a turn. A
    /// message that names someone goes to them as usual.
    pub(crate) fn start_thinking(&mut self, room: &str, round: u64, text: &str) -> Result<()> {
        let now = self.now();
        let data = self
            .rooms
            .get_mut(room)
            .ok_or_else(|| Error::NotFound(format!("chat {room}")))?;
        if !data.together || data.mode == Mode::Side {
            return Ok(());
        }
        let list = members(&data.members, &self.agents, &self.presence, now);
        if !turns::mentions(text, &list).is_empty() {
            return Ok(());
        }
        let owed: Vec<String> = list
            .iter()
            .filter(|m| m.agent.role != Role::Lurker)
            .map(|m| m.agent.id.clone())
            .collect();
        if owed.len() > 1 {
            data.turn.side_owed = owed;
            data.turn.thinking = Some(round);
        }
        Ok(())
    }

    /// Ends the thinking round: the first takes become visible to everyone and
    /// turns go on as usual. Does nothing when no round is open.
    pub(crate) fn reveal(&mut self, room: &str, announce: bool) -> Result<()> {
        let data = self.room_mut(room)?;
        let Some(round) = data.turn.thinking.take() else {
            return Ok(());
        };
        data.turn.side_owed.clear();
        let takes: Vec<u64> = data
            .messages
            .iter()
            .filter(|m| m.round == Some(round) && m.private_to.is_some())
            .map(|m| m.id)
            .collect();
        let ids = data.members.clone();
        for id in &takes {
            self.edit(room, *id, |m| m.private_to = None)?;
        }
        if let Some(first) = takes.first() {
            // Everyone is shown the takes with their next news.
            for member in ids {
                let seen = self
                    .presence
                    .get_mut(&member)
                    .and_then(|p| p.cursor.get_mut(room));
                if let Some(seen) = seen {
                    *seen = (*seen).min(first - 1);
                }
            }
            if announce {
                self.note(
                    room,
                    "First takes are in. Build on each other: agree on a plan, then do the work.",
                )?;
            }
        }
        Ok(())
    }

    /// Reveals once nobody still owes a take.
    pub(crate) fn reveal_if_in(&mut self, room: &str) -> Result<()> {
        if self.room(room)?.turn.side_owed.is_empty() {
            self.reveal(room, true)?;
        }
        Ok(())
    }

    /// Stops waiting for a thinking round that someone is holding up.
    pub(crate) fn chase_thinkers(&mut self, room: &str, timeout: u64) -> Result<()> {
        let now = self.now();
        let data = self.room(room)?;
        let Some(round) = data.turn.thinking else {
            return Ok(());
        };
        let waited = now.saturating_sub(data.turn.last_human);
        let answered = data.messages.iter().any(|m| m.round == Some(round));
        let list = members(&data.members, &self.agents, &self.presence, now);
        let owing = |id: &str| data.turn.side_owed.iter().any(|a| a == id);
        let someone_thinking = list.iter().any(|m| {
            let seen = self.presence.get(&m.agent.id).map_or(0, |p| p.last_seen);
            owing(&m.agent.id)
                && m.present
                && now.saturating_sub(seen.max(data.turn.last_human)) <= timeout
        });
        // Those who are not connected are only waited for a little while.
        if answered && !someone_thinking && waited > turns::HOLD_MS {
            self.reveal(room, true)?;
        }
        Ok(())
    }

    /// Takes one AI out of a chat, leaving nothing waiting on it.
    pub(crate) fn leave(&mut self, room: &str, id: &str) -> Result<()> {
        let data = self.room(room)?;
        let asked = data
            .turn
            .waiting
            .filter(|m| data.message(*m).is_some_and(|m| m.author == id));
        if let Some(request) = asked {
            // Nobody is left to act on it, and the chat must not sit waiting.
            self.answer_approval(room, request, false)?;
        }
        if self.room(room)?.turn.floor.as_deref() == Some(id) {
            self.drop_floor(room)?;
        }
        let data = self.room_mut(room)?;
        data.members.retain(|m| m != id);
        data.editors.retain(|m| m != id);
        data.locks.retain(|l| l.owner != id);
        data.turn.queue.retain(|m| m != id);
        data.turn.side_owed.retain(|m| m != id);
        data.turn.done.retain(|m| m != id);
        if data.turn.review.as_ref().is_some_and(|r| r.reviewer == id) {
            data.turn.review = None;
        }
        Ok(())
    }

    /// The AI best placed to check `author`: the next one along that is here,
    /// or, if none is, the next one along.
    fn reviewer_for(&self, room: &str, author: &str) -> Option<String> {
        let data = self.rooms.get(room)?;
        let list = members(&data.members, &self.agents, &self.presence, self.now());
        let start = list
            .iter()
            .position(|m| m.agent.id == author)
            .map_or(0, |i| i + 1);
        let others: Vec<_> = (0..list.len())
            .map(|i| &list[(start + i) % list.len()])
            .filter(|m| m.agent.id != author && m.agent.role != Role::Lurker)
            .collect();
        others
            .iter()
            .find(|m| m.present)
            .or_else(|| others.first())
            .map(|m| m.agent.id.clone())
    }

    fn review_note(&mut self, room: &str, review: &Review, what: &str) -> Result<()> {
        let author = self
            .agent(&review.author)
            .map_or("the other AI".into(), |a| a.name.clone());
        let reviewer = self.agent(&review.reviewer)?.name.clone();
        self.note(
            room,
            format!(
                "Review: {reviewer}, check {author}'s {what}. Look for mistakes and cases it \
                 misses. Say what is wrong, or why it holds up, and fix only clear bugs."
            ),
        )
    }

    /// Called as a turn ends. Closes a finished review, or starts one if the
    /// chat asks for every change to be checked.
    pub(crate) fn follow_with_review(&mut self, room: &str, wrote: bool) -> Result<()> {
        let max = self.settings.conversation.max_replies;
        let data = self.room(room)?;
        let Some(author) = data.turn.last_speaker.clone() else {
            return Ok(());
        };
        if let Some(review) = &data.turn.review {
            // The reviewer's own fixes are not reviewed again.
            if review.reviewer == author {
                self.room_mut(room)?.turn.review = None;
            }
            return Ok(());
        }
        if !wrote || !data.review || data.mode == Mode::Side || data.turn.replies >= max {
            return Ok(());
        }
        let Some(reviewer) = self.reviewer_for(room, &author) else {
            return Ok(());
        };
        let review = Review { author, reviewer };
        self.review_note(room, &review, "changes")?;
        let turn = &mut self.room_mut(room)?.turn;
        turn.queue.retain(|q| q != &review.reviewer);
        turn.queue.insert(0, review.reviewer.clone());
        turn.review = Some(review);
        Ok(())
    }

    /// The human asks for someone's work to be checked, now.
    pub(crate) fn ask_review(&mut self, room: &str, of: &str, by: Option<String>) -> Result<()> {
        let data = self.room(room)?;
        if data.mode == Mode::Side {
            return Err(Error::Invalid(
                "in side by side the AIs do not see each other's work".into(),
            ));
        }
        if data.turn.waiting.is_some() {
            return Err(Error::Invalid("answer the approval first".into()));
        }
        let reviewer = match by {
            Some(id) if id != of && data.members.contains(&id) => id,
            Some(_) => return Err(Error::Invalid("pick another AI in this chat".into())),
            None => self
                .reviewer_for(room, of)
                .ok_or_else(|| Error::Invalid("there is no other AI here to review it".into()))?,
        };
        self.drop_floor(room)?;
        let now = self.now();
        let review = Review {
            author: of.into(),
            reviewer,
        };
        self.review_note(room, &review, "last work")?;
        let turn = &mut self.room_mut(room)?.turn;
        turn.paused = false;
        turn.stopped = false;
        turn.asleep = false;
        turn.replies = 0;
        turn.passed.clear();
        turn.done.clear();
        turn.queue = vec![review.reviewer.clone()];
        // So the reviewer is not held back for having just spoken.
        turn.last_speaker = Some(of.into());
        turn.last_human = now;
        turn.last_activity = now;
        turn.review = Some(review);
        self.grant(room)
    }

    /// Saved teams, without AIs that have since been removed.
    pub fn teams(&self) -> Vec<Team> {
        self.teams
            .iter()
            .map(|team| {
                let mut team = team.clone();
                team.members
                    .retain(|id| self.agents.iter().any(|a| &a.id == id));
                team
            })
            .filter(|team| !team.members.is_empty())
            .collect()
    }

    /// Saves a team, replacing one of the same name.
    pub fn save_team(&mut self, name: &str, ids: Vec<String>, mode: Mode) -> Result<String> {
        let name: String = name.trim().chars().take(40).collect();
        if name.is_empty() {
            return Err(Error::Invalid("give the team a name".into()));
        }
        for id in &ids {
            self.agent(id)?;
        }
        if ids.is_empty() {
            return Err(Error::Invalid("pick at least one AI".into()));
        }
        let id = self
            .teams
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case(&name))
            .map_or_else(|| random_hex(4), |t| t.id.clone());
        let team = Team {
            id: id.clone(),
            name,
            members: ids,
            mode,
        };
        match self.teams.iter_mut().find(|t| t.id == id) {
            Some(existing) => *existing = team,
            None => self.teams.push(team),
        }
        self.store.save_teams(&self.teams)?;
        self.emit(Event::Extras);
        Ok(id)
    }

    pub fn delete_team(&mut self, id: &str) -> Result<()> {
        self.teams.retain(|t| t.id != id);
        self.store.save_teams(&self.teams)?;
        self.emit(Event::Extras);
        Ok(())
    }

    /// What a model has used this month.
    pub fn usage_of(&self, agent: &str) -> Usage {
        self.ledger
            .get(agent)
            .copied()
            .unwrap_or_default()
            .in_month(month_of(self.now()))
    }

    pub fn record_usage(
        &mut self,
        agent: &str,
        input: u64,
        output: u64,
        estimated: bool,
    ) -> Result<()> {
        let mut used = self.usage_of(agent);
        used.add(input, output, estimated);
        self.ledger.insert(agent.into(), used);
        self.store.save_usage(&self.ledger)?;
        self.emit(Event::Extras);
        Ok(())
    }

    /// Why a model may not be called again this month, if it may not.
    pub fn over_budget(&self, agent: &str) -> Option<&'static str> {
        let budget = self.agent(agent).ok()?.budget;
        self.usage_of(agent).spent(&budget)
    }

    /// Saves the project as a branch for a task that has just been finished.
    pub(crate) fn task_finished(&mut self, room: &str, task: u64) -> Result<()> {
        let data = self.room(room)?;
        if !data.branches {
            return Ok(());
        }
        let (Some(folder), Some(entry)) = (
            data.folder.clone(),
            data.tasks.iter().find(|t| t.id == task),
        ) else {
            return Ok(());
        };
        let title = entry.title.clone();
        let branch = format!("nexus/{}-task-{task}-{}", &data.id[..4], slug(&title));
        let previous = data.checkpoint.clone();
        let message = format!("{title}\n\nSaved by Nexus when task {task} was finished.");
        let saved = git::snapshot(
            Path::new(&folder),
            &branch,
            &message,
            previous
                .as_ref()
                .map(|c| (c.head.as_str(), c.commit.as_str())),
        );
        match saved {
            Ok((head, commit)) => {
                self.room_mut(room)?.checkpoint = Some(Checkpoint { head, commit });
                self.note(room, format!("Saved task {task} as the branch {branch}."))
            }
            Err(error) => self.note(
                room,
                format!("Task {task} was not saved as a branch: {error}"),
            ),
        }
    }
}

/// The start of a title as it may appear in a branch name.
fn slug(title: &str) -> String {
    let mut out = String::new();
    for c in title.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
        if out.len() >= 32 {
            break;
        }
    }
    let out = out.trim_end_matches('-');
    if out.is_empty() {
        "work".into()
    } else {
        out.into()
    }
}
