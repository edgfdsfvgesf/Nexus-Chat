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

//! Plain files under one data folder. Messages are an append-only log, where a
//! later line with the same id replaces an earlier one.

use crate::model::{Agent, Message, Room};
use crate::settings::Settings;
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub struct Store {
    root: PathBuf,
}

#[derive(Default, Serialize, Deserialize)]
struct AgentsFile {
    #[serde(default)]
    agents: Vec<Agent>,
}

/// Where each system keeps an app's data. Parameters stand in for the real
/// system and environment, so every case can be tested anywhere.
fn data_root(os: &str, var: impl Fn(&str) -> Option<OsString>, home: Option<PathBuf>) -> PathBuf {
    if let Some(dir) = var("NEXUS_HOME") {
        return dir.into();
    }
    let base = match os {
        "windows" => var("APPDATA").map(PathBuf::from),
        "macos" => home.map(|h| h.join("Library/Application Support")),
        _ => var("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|dir| dir.has_root())
            .or_else(|| home.map(|h| h.join(".local/share"))),
    };
    // Only reached on a system with no home folder at all.
    base.unwrap_or_else(std::env::temp_dir).join("Nexus")
}

/// Keeps other accounts on the computer away from tokens and chats. On Windows
/// the app data folder is already private.
fn make_private(dir: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    }
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}

/// Writes through a temporary file so a crash cannot leave half a file.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

impl Store {
    pub fn open(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        // A folder that was already there keeps the permissions it was given.
        let new = !root.exists();
        fs::create_dir_all(root.join("rooms"))?;
        if new {
            make_private(&root)?;
        }
        Ok(Self { root })
    }

    /// `NEXUS_HOME` if set, otherwise a `Nexus` folder in the user's app data.
    pub fn default_root() -> PathBuf {
        data_root(
            std::env::consts::OS,
            |name| std::env::var_os(name),
            std::env::home_dir(),
        )
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn room_dir(&self, room: &str) -> PathBuf {
        self.root.join("rooms").join(room)
    }

    pub fn settings(&self) -> Result<Settings> {
        let path = self.root.join("settings.toml");
        if !path.exists() {
            return Ok(Settings::default());
        }
        let mut settings: Settings =
            toml::from_str(&fs::read_to_string(path)?).map_err(|e| Error::Toml(e.to_string()))?;
        settings.clamp();
        Ok(settings)
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        let text = toml::to_string_pretty(settings).map_err(|e| Error::Toml(e.to_string()))?;
        write_atomic(&self.root.join("settings.toml"), text.as_bytes())
    }

    pub fn agents(&self) -> Result<Vec<Agent>> {
        let path = self.root.join("agents.toml");
        if !path.exists() {
            return Ok(Vec::new());
        }
        let file: AgentsFile =
            toml::from_str(&fs::read_to_string(path)?).map_err(|e| Error::Toml(e.to_string()))?;
        Ok(file.agents)
    }

    pub fn save_agents(&self, agents: &[Agent]) -> Result<()> {
        let file = AgentsFile {
            agents: agents.to_vec(),
        };
        let text = toml::to_string_pretty(&file).map_err(|e| Error::Toml(e.to_string()))?;
        write_atomic(&self.root.join("agents.toml"), text.as_bytes())
    }

    pub fn save_room(&self, room: &Room) -> Result<()> {
        let dir = self.room_dir(&room.id);
        fs::create_dir_all(&dir)?;
        write_atomic(&dir.join("room.json"), &serde_json::to_vec_pretty(room)?)
    }

    /// Records a new or changed message.
    pub fn append_message(&self, room: &str, message: &Message) -> Result<()> {
        let dir = self.room_dir(room);
        fs::create_dir_all(&dir)?;
        let mut line = serde_json::to_vec(message)?;
        line.push(b'\n');
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("messages.jsonl"))?
            .write_all(&line)?;
        Ok(())
    }

    pub fn delete_room(&self, room: &str) -> Result<()> {
        fs::remove_dir_all(self.room_dir(room))?;
        Ok(())
    }

    /// Loads every readable room. A damaged room or log line is skipped, not fatal.
    pub fn rooms(&self) -> Result<Vec<Room>> {
        let mut rooms = Vec::new();
        for entry in fs::read_dir(self.root.join("rooms"))? {
            let dir = entry?.path();
            let Ok(bytes) = fs::read(dir.join("room.json")) else {
                continue;
            };
            let Ok(mut room) = serde_json::from_slice::<Room>(&bytes) else {
                continue;
            };
            let log = fs::read_to_string(dir.join("messages.jsonl")).unwrap_or_default();
            let latest: BTreeMap<u64, Message> = log
                .lines()
                .filter_map(|line| serde_json::from_str::<Message>(line).ok())
                .map(|m| (m.id, m))
                .collect();
            room.messages = latest.into_values().collect();
            rooms.push(room);
        }
        Ok(rooms)
    }
}

#[cfg(test)]
mod tests {
    use super::data_root;
    use std::path::PathBuf;

    fn root(os: &str, vars: &[(&str, &str)]) -> PathBuf {
        let var = |name: &str| {
            let found = vars.iter().find(|(n, _)| *n == name);
            found.map(|(_, value)| value.into())
        };
        data_root(os, var, Some("/h".into()))
    }

    #[test]
    fn chats_stay_in_the_folder_each_system_keeps_app_data_in() {
        let mac = PathBuf::from("/h/Library/Application Support/Nexus");
        let linux = PathBuf::from("/h/.local/share/Nexus");
        assert_eq!(root("macos", &[]), mac);
        assert_eq!(root("macos", &[("XDG_DATA_HOME", "/x")]), mac);
        assert_eq!(root("linux", &[]), linux);
        assert_eq!(
            root("linux", &[("XDG_DATA_HOME", "/x")]),
            PathBuf::from("/x/Nexus")
        );
        // The specification says a relative one is to be ignored.
        assert_eq!(root("linux", &[("XDG_DATA_HOME", "x")]), linux);
        assert_eq!(
            root("windows", &[("APPDATA", "/a")]),
            PathBuf::from("/a/Nexus")
        );
        for os in ["windows", "macos", "linux"] {
            assert_eq!(root(os, &[("NEXUS_HOME", "/n")]), PathBuf::from("/n"));
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_new_data_folder_is_private() {
        use super::Store;
        use std::os::unix::fs::PermissionsExt as _;
        let dir = std::env::temp_dir().join(format!("nexus-private-{}", crate::random_hex(6)));
        Store::open(&dir).expect("store");
        let mode = std::fs::metadata(&dir)
            .expect("metadata")
            .permissions()
            .mode();
        assert_eq!(mode & 0o077, 0);
        std::fs::remove_dir_all(&dir).expect("clean up");
    }
}
