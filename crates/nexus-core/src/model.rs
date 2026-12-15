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

//! Plain data types shared by the engine, storage and the API.

use serde::{Deserialize, Serialize};

/// Author id used for the person at the keyboard.
pub const HUMAN: &str = "you";
/// Author id used for notes written by Nexus itself.
pub const SYSTEM: &str = "system";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// The human picks who speaks next.
    Structured,
    /// The AIs rotate on their own.
    #[default]
    Free,
    /// Every AI answers privately, side by side.
    Side,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    #[default]
    CodingAgent,
    ChatApp,
    /// A local or hosted model that Nexus runs itself.
    Model,
}

/// Where a model that Nexus runs is served. Its key is not kept here.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelLink {
    /// Base of an OpenAI-compatible API, such as `http://localhost:11434/v1`.
    pub url: String,
    pub name: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    #[default]
    Participant,
    /// Only speaks when mentioned.
    Lurker,
    /// Speaks first after each human message.
    Moderator,
}

/// What a model that costs money may use in one month. Zero means no limit,
/// or for a price, that none was given.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Budget {
    pub tokens: u64,
    pub dollars: f64,
    /// Price per million tokens sent and received, as the provider lists it.
    pub price_in: f64,
    pub price_out: f64,
}

impl Budget {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn cost(&self, input: u64, output: u64) -> f64 {
        (input as f64 * self.price_in + output as f64 * self.price_out) / 1_000_000.0
    }
}

/// A connected (or connectable) AI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Agent {
    pub id: String,
    pub name: String,
    pub color: String,
    /// A small picture the human chose, as a `data:` address. Empty for none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub picture: String,
    #[serde(default)]
    pub kind: Kind,
    /// Which program it runs in, for display only.
    #[serde(default)]
    pub client: String,
    #[serde(default)]
    pub role: Role,
    /// Standing instructions given to this AI when it joins.
    #[serde(default)]
    pub persona: String,
    /// Set when `kind` is [`Kind::Model`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<ModelLink>,
    /// Secret that identifies this AI on the MCP endpoint.
    pub token: String,
    // Kept last: a table in the TOML file must follow the plain values.
    #[serde(default, skip_serializing_if = "Budget::is_empty")]
    pub budget: Budget,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoteOption {
    pub label: String,
    pub voters: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileChange {
    pub path: String,
    pub added: usize,
    pub removed: usize,
    /// Content hash before the turn; `None` if the file did not exist.
    pub before: Option<String>,
    /// Content hash after the turn; `None` if the file was deleted.
    pub after: Option<String>,
    /// Changed without holding a lock on it.
    pub unlocked: bool,
}

/// Something Nexus saw an AI do while it held the turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    /// Milliseconds after the turn began.
    pub at: u64,
    /// `read`, `write`, `search`, `web`, `share`, `task`, `vote`, `ask` or `note`.
    pub kind: String,
    pub text: String,
}

/// How long a turn took and what happened in it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Work {
    pub ms: u64,
    #[serde(default)]
    pub steps: Vec<Step>,
}

/// The interactive block a message can carry.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Card {
    Approval {
        action: String,
        detail: String,
        /// `None` until the human decides.
        answer: Option<bool>,
        /// A file outside the project to share once allowed.
        share_path: Option<String>,
        /// Allowing this lets the author edit project files in this chat.
        #[serde(default)]
        grants_edits: bool,
    },
    Vote {
        question: String,
        options: Vec<VoteOption>,
    },
    Changes {
        files: Vec<FileChange>,
        undone: bool,
    },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Message {
    pub id: u64,
    pub at: u64,
    pub author: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<String>,
    /// In side-by-side mode, the only AI allowed to see this message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub private_to: Option<String>,
    #[serde(default)]
    pub reactions: u32,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub edited: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<Card>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work: Option<Work>,
    /// Set on first takes written at once, so they stay side by side.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub round: Option<u64>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskState {
    #[default]
    Todo,
    Doing,
    Done,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: u64,
    pub title: String,
    pub owner: Option<String>,
    pub state: TaskState,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileMeta {
    pub id: String,
    pub name: String,
    pub by: String,
    pub size: u64,
    pub mime: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Lock {
    /// Path relative to the project folder, with forward slashes.
    pub path: String,
    pub owner: String,
    pub reason: String,
}

/// Whose turn it is, and what is holding the room.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TurnState {
    pub floor: Option<String>,
    pub queue: Vec<String>,
    pub last_speaker: Option<String>,
    pub replies: u32,
    pub passed: Vec<String>,
    pub done: Vec<String>,
    /// AIs still to answer privately in side-by-side mode.
    pub side_owed: Vec<String>,
    /// An AI the human named, whose turn is held briefly while it connects.
    pub addressed: Option<String>,
    pub paused: bool,
    pub stopped: bool,
    pub asleep: bool,
    /// Message id of the approval the room is waiting on.
    pub waiting: Option<u64>,
    pub floor_since: u64,
    pub last_activity: u64,
    pub last_human: u64,
    /// A review that is waiting to happen or going on.
    pub review: Option<Review>,
    /// The human message everyone is giving a first take on, all at once.
    pub thinking: Option<u64>,
}

/// One AI checking what another did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Review {
    pub author: String,
    pub reviewer: String,
}

/// The last git snapshot taken in a chat, so the next one can follow it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Checkpoint {
    /// The commit that was checked out when it was taken.
    pub head: String,
    pub commit: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Room {
    pub id: String,
    pub title: String,
    pub mode: Mode,
    pub members: Vec<String>,
    #[serde(default)]
    pub folder: Option<String>,
    pub created: u64,
    #[serde(default)]
    pub brief: String,
    #[serde(default)]
    pub tasks: Vec<Task>,
    #[serde(default)]
    pub files: Vec<FileMeta>,
    #[serde(default)]
    pub locks: Vec<Lock>,
    #[serde(default)]
    pub turn: TurnState,
    /// Stored separately in an append-only log.
    #[serde(skip)]
    pub messages: Vec<Message>,
    /// AIs run by Nexus that the human has let edit this project.
    #[serde(default)]
    pub editors: Vec<String>,
    /// Another AI checks every turn that changes files.
    #[serde(default)]
    pub review: bool,
    /// Each finished task is saved as a git branch of the project.
    #[serde(default)]
    pub branches: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checkpoint: Option<Checkpoint>,
    /// Everyone thinks at once about each new message before taking turns.
    #[serde(default)]
    pub together: bool,
}

/// A group of AIs and a style, saved to start chats with.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Team {
    pub id: String,
    pub name: String,
    pub members: Vec<String>,
    #[serde(default)]
    pub mode: Mode,
}

impl Room {
    pub fn message(&self, id: u64) -> Option<&Message> {
        self.messages.iter().find(|m| m.id == id)
    }

    pub fn file(&self, id_or_name: &str) -> Option<&FileMeta> {
        self.files
            .iter()
            .rev()
            .find(|f| f.id == id_or_name || f.name == id_or_name)
    }
}
