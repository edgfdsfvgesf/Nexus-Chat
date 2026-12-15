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

//! Changing a running chat, reviews between AIs, saved teams, limits and task
//! branches.

use nexus_core::engine::{AgentSpec, Control, NewRoom, RoomChange};
use nexus_core::model::{Budget, Mode, TaskState};
use nexus_core::Nexus;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Fixture {
    nexus: Nexus,
    home: PathBuf,
    ids: Vec<String>,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.home);
    }
}

fn fixture(names: &[&str]) -> Fixture {
    let home = std::env::temp_dir().join(format!("nexus-team-{}", nexus_core::random_hex(8)));
    let mut nexus = Nexus::open(&home).unwrap();
    let ids = names
        .iter()
        .map(|name| {
            nexus
                .add_agent(AgentSpec {
                    name: (*name).into(),
                    ..Default::default()
                })
                .unwrap()
                .id
        })
        .collect();
    Fixture { nexus, home, ids }
}

impl Fixture {
    fn room(&mut self, members: &[usize], folder: Option<&Path>) -> String {
        let id = self
            .nexus
            .create_room(NewRoom {
                mode: Some(Mode::Free),
                members: members.iter().map(|&i| self.ids[i].clone()).collect(),
                goal: "build it".into(),
                folder: folder.map(|f| f.display().to_string()),
                ..Default::default()
            })
            .unwrap();
        for agent in self.ids.clone() {
            self.nexus.touch(&agent, "join_room");
            self.nexus.join(&agent, None).ok();
        }
        id
    }

    fn floor(&self, room: &str) -> Option<String> {
        self.nexus.room(room).unwrap().turn.floor.clone()
    }

    fn said(&self, room: &str, part: &str) -> bool {
        let data = self.nexus.room(room).unwrap();
        data.messages.iter().any(|m| m.text.contains(part))
    }
}

#[test]
fn a_running_chat_can_be_renamed_and_its_ais_changed() {
    let mut f = fixture(&["Aria", "Bolt", "Cleo"]);
    let room = f.room(&[0, 1], None);
    let (aria, bolt, cleo) = (f.ids[0].clone(), f.ids[1].clone(), f.ids[2].clone());
    assert_eq!(f.floor(&room), Some(aria.clone()));

    f.nexus
        .change_room(
            &room,
            RoomChange {
                title: Some("  Launch plan ".into()),
                members: Some(vec![bolt.clone(), cleo.clone()]),
                ..Default::default()
            },
        )
        .unwrap();

    let data = f.nexus.room(&room).unwrap();
    assert_eq!(data.title, "Launch plan");
    assert_eq!(data.members, vec![bolt.clone(), cleo]);
    assert!(f.said(&room, "Aria left the chat."));
    assert!(f.said(&room, "Cleo joined the chat."));
    // The turn moved on from the AI that left.
    assert_eq!(f.floor(&room), Some(bolt));
    assert!(f.nexus.send(&aria, "still me", None, Vec::new()).is_err());
}

#[test]
fn a_chat_cannot_be_left_without_ais_or_a_name() {
    let mut f = fixture(&["Aria"]);
    let room = f.room(&[0], None);
    for change in [
        RoomChange {
            members: Some(Vec::new()),
            ..Default::default()
        },
        RoomChange {
            title: Some("   ".into()),
            ..Default::default()
        },
        RoomChange {
            branches: Some(true),
            ..Default::default()
        },
    ] {
        assert!(f.nexus.change_room(&room, change).is_err());
    }
    assert_eq!(f.nexus.room(&room).unwrap().members.len(), 1);
}

#[test]
fn a_turn_that_changes_files_is_checked_by_another_ai() {
    let mut f = fixture(&["Aria", "Bolt", "Cleo"]);
    let project = f.home.join("project");
    fs::create_dir_all(&project).unwrap();
    let room = f.room(&[0, 1, 2], Some(&project));
    let (aria, bolt, cleo) = (f.ids[0].clone(), f.ids[1].clone(), f.ids[2].clone());
    f.nexus
        .change_room(
            &room,
            RoomChange {
                review: Some(true),
                ..Default::default()
            },
        )
        .unwrap();

    fs::write(project.join("app.txt"), "one").unwrap();
    // Aria hands over to Cleo, but the changes are checked first.
    f.nexus
        .send(&aria, "Done. @Cleo what next?", None, Vec::new())
        .unwrap();
    assert_eq!(f.floor(&room), Some(bolt.clone()));
    assert!(f.said(&room, "Review: Bolt, check Aria's changes."));

    // The reviewer's own fix is not reviewed again.
    fs::write(project.join("app.txt"), "two").unwrap();
    f.nexus
        .send(&bolt, "Fixed a typo.", None, Vec::new())
        .unwrap();
    assert_eq!(f.floor(&room), Some(cleo));
    assert!(f.nexus.room(&room).unwrap().turn.review.is_none());
}

#[test]
fn the_human_can_ask_for_a_review() {
    let mut f = fixture(&["Aria", "Bolt"]);
    let room = f.room(&[0, 1], None);
    let (aria, bolt) = (f.ids[0].clone(), f.ids[1].clone());
    f.nexus
        .send(&aria, "Here is my plan.", None, Vec::new())
        .unwrap();
    f.nexus.control(&room, Control::Stop).unwrap();

    f.nexus
        .control(
            &room,
            Control::Review {
                of: aria.clone(),
                by: None,
            },
        )
        .unwrap();
    assert_eq!(f.floor(&room), Some(bolt));
    assert!(f.said(&room, "Review: Bolt, check Aria's last work."));
    assert!(f
        .nexus
        .control(
            &room,
            Control::Review {
                of: aria.clone(),
                by: Some(aria),
            },
        )
        .is_err());
}

#[test]
fn teams_are_saved_by_name_and_forget_removed_ais() {
    let mut f = fixture(&["Aria", "Bolt"]);
    let both = f.ids.clone();
    let first = f
        .nexus
        .save_team("Builders", both.clone(), Mode::Free)
        .unwrap();
    let again = f
        .nexus
        .save_team("builders", vec![both[0].clone()], Mode::Structured)
        .unwrap();
    assert_eq!(first, again);
    assert_eq!(f.nexus.teams().len(), 1);

    f.nexus.save_team("Pair", both.clone(), Mode::Side).unwrap();
    f.nexus.remove_agent(&both[0]).unwrap();
    let teams = f.nexus.teams();
    assert_eq!(teams.len(), 1);
    assert_eq!(teams[0].members, vec![both[1].clone()]);

    // Saved teams are still there after a restart.
    let reopened = Nexus::open(&f.home).unwrap();
    assert_eq!(reopened.teams().len(), 1);
}

#[test]
fn a_model_stops_at_its_monthly_limit() {
    let mut f = fixture(&["Aria"]);
    let id = f.ids[0].clone();
    f.nexus
        .update_agent(
            &id,
            AgentSpec {
                name: "Aria".into(),
                budget: Some(Budget {
                    tokens: 100,
                    dollars: f64::NAN,
                    ..Budget::default()
                }),
                ..Default::default()
            },
        )
        .unwrap();
    assert!(f.nexus.over_budget(&id).is_none());
    f.nexus.record_usage(&id, 80, 30, false).unwrap();
    assert!(f.nexus.over_budget(&id).is_some());
    assert_eq!(f.nexus.usage_of(&id).calls, 1);
}

fn git(folder: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(["-c", "user.name=T", "-c", "user.email=t@localhost"])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

#[test]
fn each_finished_task_is_saved_as_a_branch_without_touching_the_checkout() {
    let mut f = fixture(&["Aria"]);
    let project = f.home.join("project");
    fs::create_dir_all(&project).unwrap();
    git(&project, &["init", "-q", "-b", "main"]);
    fs::write(project.join("readme.txt"), "start").unwrap();
    git(&project, &["add", "-A"]);
    git(&project, &["commit", "-q", "-m", "start"]);
    let head = git(&project, &["rev-parse", "HEAD"]);

    let room = f.room(&[0], Some(&project));
    f.nexus
        .change_room(
            &room,
            RoomChange {
                branches: Some(true),
                ..Default::default()
            },
        )
        .unwrap();

    fs::write(project.join("login.txt"), "login").unwrap();
    let first = f
        .nexus
        .add_task(&room, "Add the login page!", None)
        .unwrap();
    f.nexus
        .set_task(&room, first, Some(TaskState::Done))
        .unwrap();
    fs::write(project.join("signup.txt"), "signup").unwrap();
    let second = f.nexus.add_task(&room, "Sign up", None).unwrap();
    f.nexus
        .set_task(&room, second, Some(TaskState::Done))
        .unwrap();

    let prefix = format!("nexus/{}-task", &room[..4]);
    let one = format!("{prefix}-1-add-the-login-page");
    let two = format!("{prefix}-2-sign-up");
    assert_eq!(
        git(
            &project,
            &["diff", "--name-only", &format!("{one}~1"), &one]
        ),
        "login.txt"
    );
    // The second branch builds on the first, so it shows only its own change.
    assert_eq!(
        git(
            &project,
            &["diff", "--name-only", &format!("{two}~1"), &two]
        ),
        "signup.txt"
    );
    // Nothing the person had checked out or staged moved.
    assert_eq!(git(&project, &["rev-parse", "HEAD"]), head);
    assert_eq!(git(&project, &["diff", "--cached", "--name-only"]), "");
    assert_eq!(
        git(&project, &["status", "--porcelain"]),
        "?? login.txt\n?? signup.txt"
    );
}

#[test]
fn everyone_can_think_at_once_before_taking_turns() {
    let mut f = fixture(&["Aria", "Bolt"]);
    let room = f.room(&[0, 1], None);
    let (aria, bolt) = (f.ids[0].clone(), f.ids[1].clone());
    f.nexus
        .change_room(
            &room,
            RoomChange {
                together: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
    f.nexus
        .human_post(&room, "What should we call it?", None, Vec::new())
        .unwrap();

    // Nobody holds the floor, and both may answer.
    assert_eq!(f.floor(&room), None);
    assert_eq!(f.nexus.turn_of(&aria), Some(room.clone()));
    assert_eq!(f.nexus.turn_of(&bolt), Some(room.clone()));

    f.nexus.send(&bolt, "Harbor.", None, Vec::new()).unwrap();
    // Aria looks while Bolt's take is still hidden.
    match f.nexus.poll(&aria).unwrap() {
        nexus_core::engine::Poll::Ready(news) => {
            assert!(news.contains("thinking at once"), "{news}");
            assert!(!news.contains("Harbor."), "{news}");
        }
        nexus_core::engine::Poll::Wait(why) => panic!("{why}"),
    }
    assert!(f.nexus.send(&bolt, "Again.", None, Vec::new()).is_err());

    f.nexus.send(&aria, "Lantern.", None, Vec::new()).unwrap();
    // Both takes are out, and turns begin.
    assert!(f.said(&room, "First takes are in."));
    assert!(f.nexus.room(&room).unwrap().turn.thinking.is_none());
    assert_eq!(f.floor(&room), Some(bolt.clone()));

    // Aria's next turn includes Bolt's take, though it was written before
    // Aria last looked.
    f.nexus
        .send(&bolt, "Harbor it is?", None, Vec::new())
        .unwrap();
    match f.nexus.poll(&aria).unwrap() {
        nexus_core::engine::Poll::Ready(news) => {
            assert!(news.contains("Harbor."), "{news}")
        }
        nexus_core::engine::Poll::Wait(why) => panic!("{why}"),
    }
}

#[test]
fn naming_someone_skips_the_thinking_round_and_skip_ends_it() {
    let mut f = fixture(&["Aria", "Bolt"]);
    let room = f.room(&[0, 1], None);
    let bolt = f.ids[1].clone();
    f.nexus
        .change_room(
            &room,
            RoomChange {
                together: Some(true),
                ..Default::default()
            },
        )
        .unwrap();

    f.nexus
        .human_post(&room, "@Bolt just you", None, Vec::new())
        .unwrap();
    assert_eq!(f.floor(&room), Some(bolt.clone()));

    f.nexus
        .human_post(&room, "All of you", None, Vec::new())
        .unwrap();
    f.nexus.send(&bolt, "Mine.", None, Vec::new()).unwrap();
    f.nexus.control(&room, Control::Skip).unwrap();
    assert!(f.nexus.room(&room).unwrap().turn.thinking.is_none());
    assert!(f.floor(&room).is_some());
}

#[test]
fn pressing_stop_again_does_not_repeat_the_notice() {
    let mut f = fixture(&["Aria", "Bolt"]);
    let room = f.room(&[0, 1], None);
    for _ in 0..3 {
        f.nexus.control(&room, Control::Stop).unwrap();
    }
    let notices = f
        .nexus
        .room(&room)
        .unwrap()
        .messages
        .iter()
        .filter(|m| m.text.starts_with("Stopped."))
        .count();
    assert_eq!(notices, 1);
}

#[test]
fn a_shared_file_arrives_with_the_notice_and_a_plain_question() {
    let mut f = fixture(&["Aria", "Bolt"]);
    let room = f.room(&[0, 1], None);
    let aria = f.ids[0].clone();
    let outside = f.home.join("book.pdf");
    fs::write(&outside, b"%PDF-1.4").unwrap();

    f.nexus
        .share_path(&aria, &outside.to_string_lossy())
        .unwrap();
    let asked = f
        .nexus
        .room(&room)
        .unwrap()
        .messages
        .iter()
        .find(|m| m.text.starts_with("Needs your approval"))
        .cloned()
        .unwrap();
    assert!(asked.text.contains("from your computer"), "{}", asked.text);
    assert!(!asked.text.contains("secrets"));

    f.nexus.answer_approval(&room, asked.id, true).unwrap();
    let data = f.nexus.room(&room).unwrap();
    let shared = data
        .messages
        .iter()
        .find(|m| m.text == "Shared book.pdf.")
        .unwrap();
    assert_eq!(shared.attachments.len(), 1);
    assert!(data.file(&shared.attachments[0]).is_some());
}
