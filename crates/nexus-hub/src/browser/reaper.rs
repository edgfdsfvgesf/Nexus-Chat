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

//! Ends the browser with Nexus on macOS and Linux, which have nothing like the
//! job objects used on Windows.

use std::io;
use std::process::Stdio;
use tokio::process::{Child, Command};

/// A shell waiting on a pipe that only Nexus holds open. Dropping this, or
/// Nexus ending in any way at all, closes the pipe and the shell kills the
/// group.
pub struct Reaper {
    _shell: Child,
}

/// Watches over the process group that `leader` heads.
pub fn watch(leader: u32) -> io::Result<Reaper> {
    let shell = Command::new("/bin/sh")
        // `read` returns only at the end of the pipe, as nothing is written.
        .args(["-c", "read -r _; kill -9 -\"$1\"", "sh"])
        .arg(leader.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        // Ctrl C in a terminal must not end the shell before its work.
        .process_group(0)
        .spawn()?;
    Ok(Reaper { _shell: shell })
}

#[cfg(test)]
mod tests {
    use super::watch;
    use std::process::Stdio;
    use std::time::Duration;
    use tokio::io::{AsyncBufReadExt, BufReader};
    use tokio::process::Command;

    fn running(pid: &str) -> bool {
        std::process::Command::new("/bin/sh")
            .args(["-c", "kill -0 \"$1\" 2>/dev/null", "sh", pid])
            .status()
            .is_ok_and(|status| status.success())
    }

    #[tokio::test]
    async fn ends_what_the_leader_started_too() {
        // Stands in for a browser and one of its helpers.
        let mut leader = Command::new("/bin/sh")
            .args(["-c", "sleep 60 & echo $!; wait"])
            .stdout(Stdio::piped())
            .process_group(0)
            .spawn()
            .expect("leader");
        let output = leader.stdout.take().expect("output");
        let helper = BufReader::new(output)
            .lines()
            .next_line()
            .await
            .expect("read")
            .expect("the helper's number");

        let reaper = watch(leader.id().expect("id")).expect("reaper");
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(running(&helper), "killed while still wanted");
        drop(reaper);

        let ended = tokio::time::timeout(Duration::from_secs(5), leader.wait()).await;
        assert!(ended.is_ok(), "the leader is still running");
        for _ in 0..50 {
            if !running(&helper) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("the helper is still running");
    }
}
