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

//! Looking through and changing the project folder, for AIs that have no file
//! tools of their own. Every path is kept inside the folder, and files that
//! usually hold credentials are left alone.

use crate::files::{looks_private, relative, resolve_within};
use crate::{Error, Result};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// Folders nobody wants listed or searched.
const SKIPPED: [&str; 7] = [
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    ".venv",
    "__pycache__",
];
/// Characters returned by one read.
const CHUNK: usize = 20_000;
const ENTRIES: usize = 300;
const MATCHES: usize = 80;
/// The most rows one folder shows in the window.
const LISTED: usize = 1000;
/// Larger files are not searched.
const SEARCHED: u64 = 1024 * 1024;

fn walk(from: &Path) -> impl Iterator<Item = walkdir::DirEntry> {
    WalkDir::new(from)
        .follow_links(false)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|e| {
            !(e.file_type().is_dir()
                && e.depth() > 0
                && SKIPPED.contains(&e.file_name().to_string_lossy().as_ref()))
        })
        .filter_map(std::result::Result::ok)
}

fn shown(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn refuse_private(path: &str) -> Result<()> {
    if looks_private(path) {
        return Err(Error::Denied(format!(
            "{path} usually holds secrets, so it is off limits"
        )));
    }
    Ok(())
}

/// One row of the folder browser in the window.
#[derive(Debug, Serialize)]
pub struct Entry {
    pub name: String,
    pub folder: bool,
    pub size: u64,
}

/// What is directly inside a folder of the project, folders first.
pub fn entries(root: &Path, path: &str) -> Result<Vec<Entry>> {
    let folder = resolve_within(root, if path.is_empty() { "." } else { path })?;
    let mut found: Vec<Entry> = fs::read_dir(folder)?
        .flatten()
        .filter_map(|item| {
            let meta = item.metadata().ok()?;
            let name = item.file_name().to_string_lossy().into_owned();
            let hidden = if meta.is_dir() {
                SKIPPED.contains(&name.as_str())
            } else {
                looks_private(&name)
            };
            (!hidden).then(|| Entry {
                folder: meta.is_dir(),
                size: if meta.is_dir() { 0 } else { meta.len() },
                name,
            })
        })
        .take(LISTED)
        .collect();
    found.sort_by_key(|e| (!e.folder, e.name.to_lowercase()));
    Ok(found)
}

/// The full path of a project file that is safe to show.
pub fn locate(root: &Path, path: &str) -> Result<PathBuf> {
    refuse_private(path)?;
    let full = resolve_within(root, path)?;
    if !full.is_file() {
        return Err(Error::NotFound(format!("file {path}")));
    }
    Ok(full)
}

/// Every file and folder under `path`, or under the whole project.
pub fn list(root: &Path, path: Option<&str>) -> Result<String> {
    let root = root.canonicalize()?;
    let from = match path {
        Some(path) if !path.is_empty() && path != "." => resolve_within(&root, path)?,
        _ => root.clone(),
    };
    let mut names: Vec<String> = walk(&from)
        .skip(1)
        .take(ENTRIES + 1)
        .map(|e| {
            let name = shown(&root, e.path());
            if e.file_type().is_dir() {
                format!("{name}/")
            } else {
                name
            }
        })
        .collect();
    if names.len() > ENTRIES {
        names.truncate(ENTRIES);
        names.push("… more. List a folder to see inside it.".into());
    }
    Ok(if names.is_empty() {
        "The folder is empty.".into()
    } else {
        names.join("\n")
    })
}

/// The file's text from character `offset`, in parts if it is long.
pub fn read(root: &Path, path: &str, offset: usize) -> Result<String> {
    refuse_private(path)?;
    let full = resolve_within(root, path)?;
    let text = fs::read_to_string(full)
        .map_err(|_| Error::Invalid(format!("{path} is not a text file")))?;
    let mut rest = text.chars().skip(offset);
    let part: String = rest.by_ref().take(CHUNK).collect();
    Ok(if rest.next().is_some() {
        format!("{part}\n… more. Read again with offset {}.", offset + CHUNK)
    } else {
        part
    })
}

/// Lines containing `query`, ignoring case.
pub fn search(root: &Path, query: &str) -> Result<String> {
    let root = root.canonicalize()?;
    let needle = query.to_lowercase();
    if needle.trim().is_empty() {
        return Err(Error::Invalid("give something to search for".into()));
    }
    let mut found = Vec::new();
    let files = walk(&root).filter(|e| {
        e.file_type().is_file()
            && !looks_private(&e.file_name().to_string_lossy())
            && e.metadata().is_ok_and(|m| m.len() <= SEARCHED)
    });
    for file in files {
        let Ok(text) = fs::read_to_string(file.path()) else {
            continue;
        };
        let name = shown(&root, file.path());
        for (number, line) in text.lines().enumerate() {
            if line.to_lowercase().contains(&needle) {
                let line: String = line.trim().chars().take(200).collect();
                found.push(format!("{name}:{}: {line}", number + 1));
                if found.len() == MATCHES {
                    return Ok(found.join("\n"));
                }
            }
        }
    }
    Ok(if found.is_empty() {
        "No matches.".into()
    } else {
        found.join("\n")
    })
}

/// Where a write would land. The file and its folders need not exist yet, but
/// whatever part does exist must really be inside the project.
fn target(root: &Path, path: &str) -> Result<PathBuf> {
    let path = relative(path)?;
    refuse_private(&path)?;
    if path
        .split('/')
        .any(|part| part.eq_ignore_ascii_case(".git"))
    {
        return Err(Error::Denied("the .git folder is off limits".into()));
    }
    let root = root.canonicalize()?;
    let full = root.join(&path);
    let existing = full
        .ancestors()
        .find(|p| p.symlink_metadata().is_ok())
        .unwrap_or(&root);
    if existing.canonicalize()?.starts_with(&root) {
        Ok(full)
    } else {
        Err(Error::Denied(format!(
            "{path} is outside the project folder"
        )))
    }
}

/// Creates or replaces a file.
pub fn write(root: &Path, path: &str, content: &str) -> Result<()> {
    let full = target(root, path)?;
    if let Some(parent) = full.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(full, content)?;
    Ok(())
}

/// Replaces the one place `old` appears.
pub fn replace(root: &Path, path: &str, old: &str, new: &str) -> Result<()> {
    let full = target(root, path)?;
    let text =
        fs::read_to_string(&full).map_err(|_| Error::NotFound(format!("text file {path}")))?;
    match text.matches(old).count() {
        1 if !old.is_empty() => Ok(fs::write(full, text.replacen(old, new, 1))?),
        0 => Err(Error::Invalid(
            "old_text is not in the file. Read it again and copy the text exactly".into(),
        )),
        _ => Err(Error::Invalid(
            "old_text appears more than once. Include more of the surrounding lines".into(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_inside_the_folder_and_away_from_secrets() {
        let dir = std::env::temp_dir().join(format!("nexus-project-{}", crate::random_hex(6)));
        fs::create_dir_all(dir.join("site")).expect("folder");
        fs::write(dir.join(".env"), "TOKEN=1").expect("secret");

        write(&dir, "site/new/page.html", "<h1>Hi</h1>\n<p>Hi</p>").expect("write");
        assert!(list(&dir, None)
            .expect("list")
            .contains("site/new/page.html"));
        assert!(search(&dir, "token")
            .expect("search")
            .starts_with("No matches"));
        assert!(search(&dir, "<h1>")
            .expect("search")
            .contains("page.html:1"));

        assert!(replace(&dir, "site/new/page.html", "Hi", "Yo").is_err());
        replace(&dir, "site/new/page.html", "<h1>Hi", "<h1>Yo").expect("edit");
        assert!(read(&dir, "site/new/page.html", 0)
            .expect("read")
            .contains("Yo"));

        for bad in [
            "../outside.txt",
            "/etc/hosts",
            ".env",
            ".git/config",
            "a/key.pem",
        ] {
            assert!(write(&dir, bad, "x").is_err(), "{bad} was written");
        }
        assert!(read(&dir, ".env", 0).is_err());
        let _ = fs::remove_dir_all(dir);
    }
}
