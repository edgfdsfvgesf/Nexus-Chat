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

//! Turn taking. Pure functions over a room, so every rule is testable.

use crate::model::{Agent, Mode, Role, Room};

/// How long a named AI is waited for before others may go ahead.
pub(crate) const HOLD_MS: u64 = 60_000;

/// What the engine needs to know about one member.
pub struct Member<'a> {
    pub agent: &'a Agent,
    /// Seen recently enough to be offered the floor.
    pub present: bool,
}

/// Ids named with `@Name` in the text, in the order members are listed.
pub fn mentions(text: &str, members: &[Member]) -> Vec<String> {
    let lower = text.to_lowercase();
    let mut found: Vec<(usize, String)> = members
        .iter()
        .filter_map(|m| {
            let needle = format!("@{}", m.agent.name.to_lowercase());
            let at = lower.match_indices(&needle).find(|(i, _)| {
                // "@Claude" must not match inside "@Claudette".
                !lower[i + needle.len()..].starts_with(char::is_alphanumeric)
            })?;
            Some((at.0, m.agent.id.clone()))
        })
        .collect();
    found.sort();
    found.into_iter().map(|(_, id)| id).collect()
}

/// Who speaks after a human message: mentions, then moderators, then everyone
/// else starting after the last speaker. Lurkers only speak when mentioned.
fn round(room: &Room, members: &[Member], mentioned: &[String]) -> Vec<String> {
    let start = room
        .turn
        .last_speaker
        .as_ref()
        .and_then(|last| members.iter().position(|m| &m.agent.id == last))
        .map_or(0, |i| i + 1);
    let rotated = (0..members.len()).map(|i| &members[(start + i) % members.len()]);

    let mut order: Vec<String> = mentioned.to_vec();
    let mut rest: Vec<&Member> = rotated
        .filter(|m| m.agent.role != Role::Lurker && !order.contains(&m.agent.id))
        .collect();
    rest.sort_by_key(|m| m.agent.role != Role::Moderator);
    order.extend(rest.iter().map(|m| m.agent.id.clone()));
    order
}

/// A new human message resets the room and decides who goes first.
pub fn human_spoke(room: &mut Room, members: &[Member], text: &str, now: u64) {
    let mentioned = mentions(text, members);
    let order = round(room, members, &mentioned);
    let turn = &mut room.turn;
    turn.replies = 0;
    turn.passed.clear();
    turn.done.clear();
    turn.side_owed.clear();
    turn.stopped = false;
    turn.asleep = false;
    turn.paused = false;
    turn.last_speaker = None;
    turn.floor = None;
    turn.queue.clear();
    turn.last_activity = now;
    turn.last_human = now;
    turn.review = None;
    turn.thinking = None;
    turn.addressed = mentioned.first().cloned();
    match room.mode {
        Mode::Free => turn.queue = order,
        Mode::Structured => turn.queue = mentioned.into_iter().take(1).collect(),
        Mode::Side => turn.side_owed = order,
    }
}

/// Hands the floor to the first queued AI that is around to take it.
/// Returns the id if the floor changed hands.
pub fn assign_floor(room: &mut Room, members: &[Member], now: u64) -> Option<String> {
    let turn = &mut room.turn;
    if turn.floor.is_some()
        || turn.paused
        || turn.stopped
        || turn.asleep
        || turn.waiting.is_some()
        || turn.thinking.is_some()
        || room.mode == Mode::Side
    {
        return None;
    }
    if let Some(named) = turn.addressed.as_ref() {
        let waiting = turn.queue.first() == Some(named)
            && !members.iter().any(|m| &m.agent.id == named && m.present)
            && now.saturating_sub(turn.last_human) < HOLD_MS;
        if waiting {
            return None;
        }
    }
    let index = turn.queue.iter().position(|id| {
        turn.last_speaker.as_ref() != Some(id)
            && members.iter().any(|m| &m.agent.id == id && m.present)
    })?;
    let id = turn.queue.remove(index);
    turn.addressed = None;
    turn.floor = Some(id.clone());
    turn.floor_since = now;
    Some(id)
}

/// How a turn ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending<'a> {
    Spoke(&'a str),
    Passed,
}

/// Closes the current turn and lines up the next one.
pub fn end_turn(room: &mut Room, members: &[Member], ending: Ending, max_replies: u32) {
    let Some(speaker) = room.turn.floor.take() else {
        return;
    };
    let mentioned = match ending {
        Ending::Spoke(text) => mentions(text, members),
        Ending::Passed => Vec::new(),
    };
    let turn = &mut room.turn;
    turn.last_speaker = Some(speaker.clone());
    match ending {
        Ending::Spoke(_) => {
            turn.replies += 1;
            turn.passed.clear();
        }
        Ending::Passed => turn.passed.push(speaker.clone()),
    }
    if room.mode != Mode::Free {
        turn.queue.clear();
        return;
    }
    if turn.replies >= max_replies {
        turn.queue.clear();
        return;
    }
    // Whoever was just addressed goes next.
    for id in mentioned.iter().rev().filter(|id| **id != speaker) {
        turn.queue.retain(|queued| queued != id);
        turn.queue.insert(0, id.clone());
    }
    if turn.queue.is_empty() {
        let active: Vec<&Member> = members
            .iter()
            .filter(|m| m.agent.role != Role::Lurker && !turn.done.contains(&m.agent.id))
            .collect();
        // A full round of passes means there is nothing left to say.
        if active.iter().all(|m| turn.passed.contains(&m.agent.id)) {
            return;
        }
        let start = active
            .iter()
            .position(|m| m.agent.id == speaker)
            .map_or(0, |i| i + 1);
        turn.queue = (0..active.len())
            .map(|i| active[(start + i) % active.len()].agent.id.clone())
            .filter(|id| *id != speaker)
            .collect();
    }
}

/// Word overlap between two messages, from 0 to 1.
pub fn similarity(a: &str, b: &str) -> f32 {
    use std::collections::HashSet;
    let words = |s: &str| -> HashSet<String> {
        s.to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let (a, b) = (words(a), words(b));
    let union = a.union(&b).count();
    if union == 0 {
        return 0.0;
    }
    a.intersection(&b).count() as f32 / union as f32
}
