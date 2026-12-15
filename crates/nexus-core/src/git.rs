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

//! Saves the project as a git branch without touching what is checked out.
//!
//! A snapshot is built in an index of its own, so the person's branch, staged
//! files and working folder stay exactly as they were.

use crate::{random_hex, Error, Result};
use std::path::Path;
use std::process::{Command, Stdio};

/// Whether the folder is the working tree of a git repository.
pub fn is_repository(folder: &Path) -> bool {
    run(folder, None, &["rev-parse", "--is-inside-work-tree"]).is_ok_and(|out| out == "true")
}

/// Commits the folder as it is now onto `branch` and returns the commit. It
/// follows `previous` while the checked-out commit is still the one that was
/// there when `previous` was taken, so each branch shows one task's changes.
pub fn snapshot(
    folder: &Path,
    branch: &str,
    message: &str,
    previous: Option<(&str, &str)>,
) -> Result<(String, String)> {
    let git_dir = run(folder, None, &["rev-parse", "--absolute-git-dir"])?;
    let head = run(folder, None, &["rev-parse", "--verify", "--quiet", "HEAD"]).unwrap_or_default();
    let index = Path::new(&git_dir).join(format!("nexus-index-{}", random_hex(4)));
    let tree = write_tree(folder, &index, &head);
    let _ = std::fs::remove_file(&index);
    let tree = tree?;

    let parent = match previous {
        Some((old_head, commit)) if old_head == head && exists(folder, commit) => commit,
        _ => head.as_str(),
    };
    let mut args = vec!["commit-tree", tree.as_str(), "-m", message];
    if !parent.is_empty() {
        args.extend(["-p", parent]);
    }
    let commit = run(folder, None, &args)?;
    run(
        folder,
        None,
        &["update-ref", &format!("refs/heads/{branch}"), &commit],
    )?;
    Ok((head, commit))
}

fn exists(folder: &Path, commit: &str) -> bool {
    run(
        folder,
        None,
        &["cat-file", "-e", &format!("{commit}^{{commit}}")],
    )
    .is_ok()
}

fn write_tree(folder: &Path, index: &Path, head: &str) -> Result<String> {
    if !head.is_empty() {
        run(folder, Some(index), &["read-tree", head])?;
    }
    run(folder, Some(index), &["add", "-A"])?;
    run(folder, Some(index), &["write-tree"])
}

fn run(folder: &Path, index: Option<&Path>, args: &[&str]) -> Result<String> {
    let mut command = Command::new("git");
    command
        .arg("-C")
        .arg(folder)
        // Nothing configured in the folder gets to run a program of its own.
        .args([
            "-c",
            "core.hooksPath=no-hooks",
            "-c",
            "core.fsmonitor=false",
        ])
        .args(args)
        .stdin(Stdio::null())
        // A commit needs a name even where git has none set.
        .env("GIT_AUTHOR_NAME", "Nexus")
        .env("GIT_AUTHOR_EMAIL", "nexus@localhost")
        .env("GIT_COMMITTER_NAME", "Nexus")
        .env("GIT_COMMITTER_EMAIL", "nexus@localhost");
    if let Some(index) = index {
        command.env("GIT_INDEX_FILE", index);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        // No console window flashes up from the desktop app.
        command.creation_flags(0x0800_0000);
    }
    let output = command
        .output()
        .map_err(|e| Error::Invalid(format!("git could not be run: {e}")))?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr);
        return Err(Error::Invalid(format!("git: {}", said.trim())));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}
