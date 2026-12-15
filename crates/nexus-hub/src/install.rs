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

//! Writes the Nexus server into an AI app's own settings, so nobody has to copy
//! it there by hand. The person is shown the change and asked first, a copy of
//! the file is kept, and nothing else in it is touched.

use crate::connect::{pretty, Link};
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

/// The apps that can be set up from here, in the order they are offered.
pub const CLIENTS: [&str; 5] = [
    "Claude Code",
    "Codex",
    "Claude Desktop",
    "Gemini CLI",
    "Cursor",
];

/// Where this computer keeps things. Tests point it somewhere else.
pub struct Places {
    pub home: PathBuf,
    /// Where apps keep their settings: `AppData\Roaming` on Windows.
    pub app_data: PathBuf,
    /// Windows Store apps keep theirs under here.
    pub packages: Option<PathBuf>,
    pub path: Vec<PathBuf>,
    pub codex_home: Option<PathBuf>,
}

impl Places {
    pub fn here() -> Option<Self> {
        let var = |name| std::env::var_os(name).map(PathBuf::from);
        let home = var("USERPROFILE").or_else(|| var("HOME"))?;
        let app_data = var("APPDATA").unwrap_or_else(|| {
            if cfg!(target_os = "macos") {
                home.join("Library/Application Support")
            } else {
                var("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"))
            }
        });
        let path = std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).collect())
            .unwrap_or_default();
        Some(Self {
            packages: var("LOCALAPPDATA").map(|p| p.join("Packages")),
            codex_home: var("CODEX_HOME"),
            home,
            app_data,
            path,
        })
    }

    fn program(&self, name: &str) -> Option<PathBuf> {
        let names: &[String] = &if cfg!(windows) {
            vec![format!("{name}.exe"), format!("{name}.cmd")]
        } else {
            vec![name.to_owned()]
        };
        self.path
            .iter()
            .cloned()
            // Where Claude Code's own installer puts it.
            .chain([self.home.join(".local/bin")])
            .flat_map(|dir| names.iter().map(move |n| dir.join(n)))
            .find(|p| p.is_file())
    }

    /// The settings file of an app that is installed here.
    fn file(&self, client: &str) -> Option<PathBuf> {
        let in_folder = |dir: PathBuf, file: &str| dir.is_dir().then(|| dir.join(file));
        match client {
            "Codex" => in_folder(
                self.codex_home
                    .clone()
                    .unwrap_or_else(|| self.home.join(".codex")),
                "config.toml",
            ),
            "Gemini CLI" => in_folder(self.home.join(".gemini"), "settings.json"),
            "Cursor" => in_folder(self.home.join(".cursor"), "mcp.json"),
            "Claude Desktop" => self
                .store_claude()
                .or_else(|| Some(self.app_data.join("Claude")).filter(|d| d.is_dir()))
                .map(|dir| dir.join("claude_desktop_config.json")),
            _ => None,
        }
    }

    /// The Windows Store build of Claude reads its own copy of `AppData`.
    fn store_claude(&self) -> Option<PathBuf> {
        fs::read_dir(self.packages.as_ref()?)
            .ok()?
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("Claude_"))
            .map(|e| e.path().join("LocalCache/Roaming/Claude"))
            .find(|dir| dir.is_dir())
    }
}

/// The apps found on this computer that can be set up for the person.
pub fn found(places: &Places) -> Vec<&'static str> {
    CLIENTS
        .into_iter()
        .filter(|client| match *client {
            "Claude Code" => places.program("claude").is_some(),
            other => places.file(other).is_some(),
        })
        .collect()
}

/// What setting an app up would change.
#[derive(Serialize)]
pub struct Plan {
    /// The file that would change, or the program that would run.
    pub target: String,
    /// What would be added.
    pub change: String,
    /// There is a `nexus` entry already, which this replaces.
    pub replaces: bool,
}

fn missing(client: &str) -> String {
    format!("{client} was not found on this computer")
}

pub fn plan(places: &Places, client: &str, link: &Link) -> Result<Plan, String> {
    if client == "Claude Code" {
        let program = places.program("claude").ok_or_else(|| missing(client))?;
        return Ok(Plan {
            target: program.display().to_string(),
            change: link.claude_line(),
            replaces: claude_has_nexus(places),
        });
    }
    let file = places.file(client).ok_or_else(|| missing(client))?;
    let old = read(&file)?;
    let (change, replaces) = if client == "Codex" {
        (link.codex_table(), codex_has_nexus(&old)?)
    } else {
        let servers = json!({ "mcpServers": { "nexus": link.json_server(client) } });
        let existing = parse(&old)?;
        (
            pretty(&servers),
            existing["mcpServers"]["nexus"].is_object(),
        )
    };
    Ok(Plan {
        target: file.display().to_string(),
        change,
        replaces,
    })
}

/// Makes the change `plan` described.
pub async fn apply(places: &Places, client: &str, link: &Link) -> Result<String, String> {
    if client == "Claude Code" {
        let program = places.program("claude").ok_or_else(|| missing(client))?;
        if claude_has_nexus(places) {
            // Adding over an entry is refused, so the old one goes first.
            let _ = run(&program, ["mcp", "remove", "--scope", "user", "nexus"]).await;
        }
        run(&program, link.claude_args()).await?;
        return Ok("Added. Now open a new Claude Code session.".into());
    }
    let file = places.file(client).ok_or_else(|| missing(client))?;
    let old = read(&file)?;
    let new = if client == "Codex" {
        splice(&old, &link.codex_table())?
    } else {
        merge(&old, link.json_server(client))?
    };
    keep_copy(&file)?;
    write(&file, &new)?;
    Ok(format!("Added. Now restart {client}."))
}

async fn run<S: AsRef<OsStr>>(
    program: &Path,
    args: impl IntoIterator<Item = S>,
) -> Result<(), String> {
    let mut command = tokio::process::Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    let output = tokio::time::timeout(Duration::from_secs(60), command.output())
        .await
        .map_err(|_| "Claude Code took too long to answer".to_owned())?
        .map_err(|e| format!("Claude Code could not be run: {e}"))?;
    if output.status.success() {
        return Ok(());
    }
    let said: String = String::from_utf8_lossy(&output.stderr)
        .trim()
        .chars()
        .take(200)
        .collect();
    Err(format!("Claude Code said: {said}"))
}

/// The file's text, or nothing if it is not there yet.
fn read(file: &Path) -> Result<String, String> {
    match fs::read_to_string(file) {
        Ok(text) => Ok(text.trim_start_matches('\u{feff}').to_owned()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(format!("{} could not be read: {e}", file.display())),
    }
}

fn write(file: &Path, text: &str) -> Result<(), String> {
    let temporary = file.with_extension("nexus-tmp");
    fs::write(&temporary, text)
        .and_then(|()| fs::rename(&temporary, file))
        .map_err(|e| format!("{} could not be written: {e}", file.display()))
}

/// Keeps the file as it was before Nexus first changed it.
fn keep_copy(file: &Path) -> Result<(), String> {
    let mut name = file.as_os_str().to_owned();
    name.push(".before-nexus");
    let copy = PathBuf::from(name);
    if file.is_file() && !copy.exists() {
        fs::copy(file, &copy).map_err(|e| format!("a copy could not be made: {e}"))?;
    }
    Ok(())
}

fn parse(text: &str) -> Result<Value, String> {
    if text.trim().is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_str::<Value>(text)
        .ok()
        .filter(Value::is_object)
        .ok_or_else(|| {
            "that app's settings file is not plain JSON, so Nexus will not touch it. Add the \
             setup by hand"
                .into()
        })
}

fn merge(old: &str, server: Value) -> Result<String, String> {
    let mut settings = parse(old)?;
    let servers = settings
        .as_object_mut()
        .map(|m| {
            m.entry("mcpServers")
                .or_insert_with(|| Value::Object(Map::new()))
        })
        .and_then(Value::as_object_mut)
        .ok_or("the mcpServers entry in that file is not what was expected")?;
    servers.insert("nexus".into(), server);
    Ok(pretty(&settings) + "\n")
}

fn table(text: &str) -> Result<toml::Table, String> {
    text.parse::<toml::Table>()
        .map_err(|_| "Codex's config.toml could not be read. Add the setup by hand".into())
}

fn codex_has_nexus(text: &str) -> Result<bool, String> {
    Ok(table(text)?
        .get("mcp_servers")
        .and_then(|s| s.get("nexus"))
        .is_some())
}

/// Replaces the `nexus` server's tables, leaving every other line as written.
fn splice(old: &str, block: &str) -> Result<String, String> {
    table(old)?;
    let mut kept = Vec::new();
    let mut inside = false;
    for line in old.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            let name: String = trimmed
                .trim_start_matches('[')
                .split(']')
                .next()
                .unwrap_or_default()
                .replace(['"', '\'', ' '], "");
            inside = name == "mcp_servers.nexus" || name.starts_with("mcp_servers.nexus.");
        }
        if !inside {
            kept.push(line);
        }
    }
    let mut new = kept.join("\n").trim_end().to_owned();
    if !new.is_empty() {
        new.push_str("\n\n");
    }
    new.push_str(block);
    new.push('\n');
    // A file that writes the entry some other way would now name it twice.
    table(&new)?;
    Ok(new)
}

/// Whether Claude Code already has a server called `nexus`.
fn claude_has_nexus(places: &Places) -> bool {
    fs::read_to_string(places.home.join(".claude.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .is_some_and(|v| v["mcpServers"]["nexus"].is_object())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link() -> Link {
        Link {
            url: "http://127.0.0.1:7777/mcp".into(),
            token: "nx_abc".into(),
            bridge: "nexus".into(),
        }
    }

    fn sandbox() -> Places {
        let home =
            std::env::temp_dir().join(format!("nexus-install-{}", nexus_core::random_hex(6)));
        fs::create_dir_all(home.join("app_data")).unwrap();
        Places {
            app_data: home.join("app_data"),
            packages: None,
            path: Vec::new(),
            codex_home: None,
            home,
        }
    }

    #[test]
    fn codex_keeps_everything_else_as_it_was() {
        let old = "# mine\nmodel = \"x\"\n\n[mcp_servers.nexus]\nurl = \"old\"\n[mcp_servers.nexus.env]\nA = \"1\"\n\n[mcp_servers.other]\ncommand = \"o\" # keep\n";
        let new = splice(old, &link().codex_table()).unwrap();
        assert!(new.starts_with("# mine\nmodel = \"x\"\n"));
        assert!(new.contains("command = \"o\" # keep"));
        assert!(!new.contains("\"old\""));
        assert!(!new.contains("A = \"1\""));
        assert_eq!(new.matches("[mcp_servers.nexus]").count(), 1);
        assert_eq!(
            table(&new).unwrap()["mcp_servers"]["nexus"]["url"].as_str(),
            Some("http://127.0.0.1:7777/mcp")
        );
        // Written another way, it is left for the person.
        let inline = "mcp_servers = { nexus = { url = \"u\" } }";
        assert!(splice(inline, &link().codex_table()).is_err());
    }

    #[test]
    fn json_settings_are_merged_not_replaced() {
        let old = r#"{ "theme": "dark", "mcpServers": { "other": { "url": "o" } } }"#;
        let new = merge(old, link().json_server("Cursor")).unwrap();
        let value: Value = serde_json::from_str(&new).unwrap();
        assert_eq!(value["theme"], "dark");
        assert_eq!(value["mcpServers"]["other"]["url"], "o");
        assert_eq!(
            value["mcpServers"]["nexus"]["url"],
            "http://127.0.0.1:7777/mcp"
        );
        // The person's own order is kept.
        assert!(new.find("theme").unwrap() < new.find("mcpServers").unwrap());
        assert!(merge("// comments\n{}", link().json_server("Cursor")).is_err());
    }

    #[tokio::test]
    async fn an_app_is_set_up_with_a_copy_of_its_file_kept() {
        let places = sandbox();
        assert!(found(&places).is_empty());
        fs::create_dir_all(places.home.join(".gemini")).unwrap();
        let file = places.home.join(".gemini/settings.json");
        fs::write(&file, "{\"theme\":\"dark\"}").unwrap();
        assert_eq!(found(&places), ["Gemini CLI"]);
        assert!(!plan(&places, "Gemini CLI", &link()).unwrap().replaces);
        apply(&places, "Gemini CLI", &link()).await.unwrap();
        assert!(plan(&places, "Gemini CLI", &link()).unwrap().replaces);
        let copy = places.home.join(".gemini/settings.json.before-nexus");
        assert_eq!(fs::read_to_string(copy).unwrap(), "{\"theme\":\"dark\"}");
        assert!(apply(&places, "Cursor", &link()).await.is_err());
        let _ = fs::remove_dir_all(&places.home);
    }
}
