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

//! Lists folders, so a project can be picked instead of typed.

use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

const LIMIT: usize = 500;

#[derive(Serialize)]
pub struct Entry {
    pub name: String,
    pub path: String,
}

#[derive(Serialize)]
pub struct Listing {
    pub path: String,
    pub parent: Option<String>,
    /// Inside a git repository, so finished tasks can be saved as branches.
    pub git: bool,
    pub folders: Vec<Entry>,
    /// Starting points: the home folder, common ones in it, and the drives.
    pub places: Vec<Entry>,
}

/// Whether the folder or one above it holds a git repository.
pub fn in_repository(folder: &Path) -> bool {
    folder.ancestors().any(|a| a.join(".git").exists())
}

fn home() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

fn entry(name: impl Into<String>, path: &Path) -> Entry {
    Entry {
        name: name.into(),
        path: path.display().to_string(),
    }
}

fn places() -> Vec<Entry> {
    let mut places = Vec::new();
    if let Some(home) = home() {
        places.push(entry("Home", &home));
        for name in ["Desktop", "Documents", "Downloads"] {
            let dir = home.join(name);
            if dir.is_dir() {
                places.push(entry(name, &dir));
            }
        }
    }
    if cfg!(windows) {
        // A and B are floppy letters, and asking after them can stall.
        for letter in 'C'..='Z' {
            let drive = format!("{letter}:\\");
            if Path::new(&drive).is_dir() {
                places.push(entry(drive.clone(), Path::new(&drive)));
            }
        }
    } else {
        places.push(entry("/", Path::new("/")));
    }
    places
}

fn hidden(entry: &fs::DirEntry) -> bool {
    let named = entry.file_name().to_string_lossy().starts_with(['.', '$']);
    #[cfg(windows)]
    let marked = {
        use std::os::windows::fs::MetadataExt as _;
        // Hidden or system.
        entry
            .metadata()
            .is_ok_and(|m| m.file_attributes() & 0x6 != 0)
    };
    #[cfg(not(windows))]
    let marked = false;
    named || marked
}

/// The folders inside `path`, or inside the home folder when it is empty.
pub fn list(path: &str) -> Result<Listing, String> {
    let dir = match path.trim() {
        "" => home().ok_or("there is no home folder")?,
        typed => PathBuf::from(typed),
    };
    if !dir.is_absolute() || !dir.is_dir() {
        return Err(format!("{} is not a folder", dir.display()));
    }
    let mut folders: Vec<Entry> = fs::read_dir(&dir)
        .map_err(|_| "that folder cannot be opened".to_owned())?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()) && !hidden(e))
        .take(LIMIT)
        .map(|e| entry(e.file_name().to_string_lossy(), &e.path()))
        .collect();
    folders.sort_by_key(|f| f.name.to_lowercase());
    Ok(Listing {
        path: dir.display().to_string(),
        parent: dir.parent().map(|p| p.display().to_string()),
        git: in_repository(&dir),
        folders,
        places: places(),
    })
}
