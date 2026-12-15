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

use crate::model::{Agent, Message, Room, Team};
use crate::settings::Settings;
use crate::usage::Ledger;
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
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
        fs::create_dir_all(root.join("rooms"))?;
        Ok(Self { root })
    }

    /// `NEXUS_HOME` if set, otherwise a `Nexus` folder in the user's app data.
    pub fn default_root() -> PathBuf {
        if let Some(dir) = std::env::var_os("NEXUS_HOME") {
            return dir.into();
        }
        std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("XDG_DATA_HOME"))
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("Nexus")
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

    pub fn teams(&self) -> Result<Vec<Team>> {
        self.json("teams.json")
    }

    pub fn save_teams(&self, teams: &[Team]) -> Result<()> {
        write_atomic(
            &self.root.join("teams.json"),
            &serde_json::to_vec_pretty(teams)?,
        )
    }

    /// Tokens used by the models Nexus runs. A damaged file starts over.
    pub fn usage(&self) -> Ledger {
        self.json("usage.json").unwrap_or_default()
    }

    pub fn save_usage(&self, ledger: &Ledger) -> Result<()> {
        write_atomic(
            &self.root.join("usage.json"),
            &serde_json::to_vec_pretty(ledger)?,
        )
    }

    fn json<T: Default + serde::de::DeserializeOwned>(&self, name: &str) -> Result<T> {
        let path = self.root.join(name);
        if !path.exists() {
            return Ok(T::default());
        }
        Ok(serde_json::from_slice(&fs::read(path)?)?)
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
