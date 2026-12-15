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

//! Everything on the settings page, saved as `settings.toml`.

use crate::model::Mode;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub general: General,
    pub appearance: Appearance,
    pub conversation: Conversation,
    pub files: Files,
    pub network: Network,
    pub notifications: Notifications,
    pub data: Data,
    pub browser: Browser,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    pub autostart: bool,
    pub start_in_tray: bool,
    pub close_to_tray: bool,
    pub default_folder: String,
    /// Look for a new version when Nexus is opened.
    pub auto_update: bool,
    /// The first-run setup has been finished or skipped.
    pub welcomed: bool,
}

impl Default for General {
    fn default() -> Self {
        Self {
            autostart: false,
            start_in_tray: false,
            close_to_tray: true,
            default_folder: String::new(),
            auto_update: true,
            welcomed: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub theme: String,
    pub accent: String,
    /// What Liquid glass floats over: "colour" (the picture), "black", "white" or a #rrggbb.
    pub backdrop: String,
    pub corners: String,
    pub density: String,
    pub font: String,
    pub bubbles: bool,
    pub timestamps: bool,
    pub avatars: bool,
    pub motion: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: "black".into(),
            accent: "#e4e4e7".into(),
            backdrop: "colour".into(),
            corners: "rounded".into(),
            density: "comfortable".into(),
            font: "14".into(),
            bubbles: false,
            timestamps: true,
            avatars: true,
            motion: true,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DoneRule {
    /// The first AI to say it is done hands the room back to you.
    #[default]
    Confirm,
    /// Every AI has to agree first.
    All,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Conversation {
    pub default_mode: Mode,
    pub max_replies: u32,
    pub sleep_minutes: u64,
    /// How long the AI holding the floor may stay silent before it is skipped.
    pub turn_timeout_secs: u64,
    /// How long one `wait_for_turn` call blocks.
    pub poll_secs: u64,
    pub done_rule: DoneRule,
    pub detect_loops: bool,
    /// New chats start with everyone thinking at once.
    pub think_together: bool,
    /// AIs keep waiting after a chat stops or sleeps, so the next chat reaches them
    /// without being asked again. It costs a little of their usage while they wait.
    pub stay_parked: bool,
}

impl Default for Conversation {
    fn default() -> Self {
        Self {
            default_mode: Mode::Free,
            max_replies: 12,
            sleep_minutes: 10,
            turn_timeout_secs: 300,
            poll_secs: 45,
            done_rule: DoneRule::Confirm,
            detect_loops: true,
            think_together: false,
            stay_parked: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Files {
    pub ask_outside: bool,
    pub max_upload_mb: u64,
    pub locks: bool,
    pub snapshots: bool,
    pub secret_scan: bool,
}

impl Default for Files {
    fn default() -> Self {
        Self {
            ask_outside: true,
            max_upload_mb: 50,
            locks: true,
            snapshots: true,
            secret_scan: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Network {
    pub port: u16,
    pub mark_peers_untrusted: bool,
    pub tunnel_hours: u64,
    pub cloudflared_path: String,
}

impl Default for Network {
    fn default() -> Self {
        Self {
            port: 7777,
            mark_peers_untrusted: true,
            tunnel_hours: 4,
            cloudflared_path: "cloudflared".into(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Volume {
    Quiet,
    #[default]
    Normal,
    Loud,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Notifications {
    pub approval: bool,
    pub done: bool,
    pub dropped: bool,
    /// Sounds for messages, approvals and finished goals.
    pub sounds: bool,
    pub volume: Volume,
    /// A tick on buttons and switches.
    pub click_sounds: bool,
}

impl Default for Notifications {
    fn default() -> Self {
        Self {
            approval: true,
            done: true,
            dropped: true,
            sounds: true,
            volume: Volume::Normal,
            click_sounds: false,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Data {
    /// Delete chats untouched for this many days. Zero keeps them forever.
    pub delete_after_days: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Browser {
    /// Lets the AIs in a chat use the built-in web browser.
    pub enabled: bool,
    /// An optional key for the person's own account with the search service
    /// (exa.ai). Search works without one.
    pub search_key: String,
}

impl Default for Browser {
    fn default() -> Self {
        Self {
            enabled: true,
            search_key: String::new(),
        }
    }
}

fn is_hex(text: &str) -> bool {
    text.len() == 7 && text.starts_with('#') && text[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

impl Settings {
    /// Keeps hand-edited or hostile values inside sane bounds.
    pub fn clamp(&mut self) {
        let c = &mut self.conversation;
        c.max_replies = c.max_replies.clamp(1, 200);
        c.sleep_minutes = c.sleep_minutes.clamp(1, 24 * 60);
        c.turn_timeout_secs = c.turn_timeout_secs.clamp(30, 3600);
        c.poll_secs = c.poll_secs.clamp(1, 55);
        self.files.max_upload_mb = self.files.max_upload_mb.clamp(1, 500);
        self.network.tunnel_hours = self.network.tunnel_hours.clamp(1, 24);
        let a = &mut self.appearance;
        if !matches!(a.backdrop.as_str(), "colour" | "black" | "white") && !is_hex(&a.backdrop) {
            a.backdrop = "colour".into();
        }
        // A pasted key often brings spaces or a line break with it.
        self.browser.search_key.retain(|c| c.is_ascii_graphic());
    }
}
