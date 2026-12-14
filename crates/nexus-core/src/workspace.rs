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

//! Snapshots of the project folder, so a turn's edits can be shown and undone.

use crate::model::FileChange;
use crate::{hex, Result};
use sha2::{Digest, Sha256};
use similar::{ChangeTag, TextDiff};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use walkdir::WalkDir;

const MAX_FILES: usize = 4000;
const MAX_FILE_BYTES: u64 = 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 64 * 1024 * 1024;
const SKIPPED_DIRS: [&str; 7] = [
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    ".venv",
    "__pycache__",
];

#[derive(Clone)]
pub struct Stamp {
    hash: String,
    len: u64,
    modified: Option<SystemTime>,
}

/// Relative path to the state of the file at one moment.
pub type Snapshot = BTreeMap<String, Stamp>;

/// Records the folder, keeping a copy of each file's content in `blobs`.
/// Files unchanged since `previous` are not read again.
pub fn snapshot(folder: &Path, blobs: &Path, previous: &Snapshot) -> Result<Snapshot> {
    fs::create_dir_all(blobs)?;
    let mut shot = Snapshot::new();
    let mut total = 0;
    let walk = WalkDir::new(folder).follow_links(false).into_iter();
    let entries = walk.filter_entry(|e| {
        !(e.file_type().is_dir()
            && e.depth() > 0
            && SKIPPED_DIRS.contains(&e.file_name().to_string_lossy().as_ref()))
    });
    for entry in entries.filter_map(std::result::Result::ok) {
        if shot.len() >= MAX_FILES || total >= MAX_TOTAL_BYTES {
            break;
        }
        if !entry.file_type().is_file() {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        if meta.len() > MAX_FILE_BYTES {
            continue;
        }
        let Ok(path) = entry.path().strip_prefix(folder) else {
            continue;
        };
        let path = path.to_string_lossy().replace('\\', "/");
        let modified = meta.modified().ok();
        total += meta.len();

        if let Some(old) = previous.get(&path) {
            if old.len == meta.len() && old.modified == modified {
                shot.insert(path, old.clone());
                continue;
            }
        }
        let Ok(bytes) = fs::read(entry.path()) else {
            continue;
        };
        let hash = hash_of(&bytes);
        let blob = blobs.join(&hash);
        if !blob.exists() {
            fs::write(blob, &bytes)?;
        }
        shot.insert(
            path,
            Stamp {
                hash,
                len: meta.len(),
                modified,
            },
        );
    }
    Ok(shot)
}

fn hash_of(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn read_blob(blobs: &Path, hash: Option<&String>) -> String {
    hash.and_then(|h| fs::read(blobs.join(h)).ok())
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default()
}

/// What differs between two snapshots, with line counts.
pub fn changes(before: &Snapshot, after: &Snapshot, blobs: &Path) -> Vec<FileChange> {
    let mut paths: Vec<&String> = before.keys().chain(after.keys()).collect();
    paths.sort();
    paths.dedup();
    paths
        .into_iter()
        .filter_map(|path| {
            let old = before.get(path).map(|s| s.hash.clone());
            let new = after.get(path).map(|s| s.hash.clone());
            if old == new {
                return None;
            }
            let (a, b) = (
                read_blob(blobs, old.as_ref()),
                read_blob(blobs, new.as_ref()),
            );
            let diff = TextDiff::from_lines(&a, &b);
            let count = |tag| diff.iter_all_changes().filter(|c| c.tag() == tag).count();
            Some(FileChange {
                path: path.clone(),
                added: count(ChangeTag::Insert),
                removed: count(ChangeTag::Delete),
                before: old,
                after: new,
                unlocked: false,
            })
        })
        .collect()
}

/// Lines of one change as `(kind, text)`, where kind is `add`, `del` or empty.
/// Unchanged runs are trimmed to three lines of context.
pub fn diff_lines(change: &FileChange, blobs: &Path) -> Vec<(&'static str, String)> {
    let a = read_blob(blobs, change.before.as_ref());
    let b = read_blob(blobs, change.after.as_ref());
    let diff = TextDiff::from_lines(&a, &b);
    let mut lines = vec![("meta", change.path.clone())];
    for group in diff.grouped_ops(3) {
        lines.push(("meta", "…".to_owned()));
        for op in group {
            for item in diff.iter_changes(&op) {
                let (kind, sign) = match item.tag() {
                    ChangeTag::Insert => ("add", '+'),
                    ChangeTag::Delete => ("del", '-'),
                    ChangeTag::Equal => ("", ' '),
                };
                let text = item.to_string_lossy();
                lines.push((kind, format!("{sign} {}", text.trim_end())));
            }
        }
    }
    lines
}

/// Restores the earlier version of each file. A file edited again since the
/// turn is left alone and returned in the list of skipped paths.
pub fn undo(folder: &Path, blobs: &Path, changes: &[FileChange]) -> Result<Vec<String>> {
    let mut skipped = Vec::new();
    for change in changes {
        let Ok(relative) = crate::files::relative(&change.path) else {
            skipped.push(change.path.clone());
            continue;
        };
        let target: PathBuf = folder.join(relative);
        let current = fs::read(&target).ok().map(|b| hash_of(&b));
        if current != change.after {
            skipped.push(change.path.clone());
            continue;
        }
        match &change.before {
            Some(hash) => {
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::write(&target, fs::read(blobs.join(hash))?)?;
            }
            None => fs::remove_file(&target)?,
        }
    }
    Ok(skipped)
}
