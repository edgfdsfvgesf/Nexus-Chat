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

//! The turn rules, safety limits and file protections, through the public API.

use nexus_core::engine::{AgentSpec, Control, NewRoom, Poll};
use nexus_core::model::{Card, Mode, Role};
use nexus_core::Nexus;
use std::fs;
use std::path::PathBuf;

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
    let home = std::env::temp_dir().join(format!("nexus-test-{}", nexus_core::random_hex(8)));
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
    fn room(&mut self, mode: Mode, goal: &str, folder: Option<String>) -> String {
        let id = self
            .nexus
            .create_room(NewRoom {
                mode: Some(mode),
                members: self.ids.clone(),
                goal: goal.into(),
                folder,
                ..Default::default()
            })
            .unwrap();
        // Everyone connects.
        for agent in self.ids.clone() {
            self.nexus.touch(&agent, "join_room");
            self.nexus.join(&agent, None).unwrap();
        }
        id
    }

    fn floor(&self, room: &str) -> Option<usize> {
        let floor = self.nexus.room(room).unwrap().turn.floor.clone()?;
        self.ids.iter().position(|i| *i == floor)
    }

    fn send(&mut self, agent: usize, text: &str) -> nexus_core::Result<String> {
        let id = self.ids[agent].clone();
        self.nexus.send(&id, text, None, Vec::new())
    }

    fn ready(&mut self, agent: usize) -> bool {
        let id = self.ids[agent].clone();
        matches!(self.nexus.poll(&id).unwrap(), Poll::Ready(_))
    }
}

#[test]
fn free_talk_rotates_and_enforces_turns() {
    let mut f = fixture(&["Claude", "Codex", "Gemini"]);
    let room = f.room(Mode::Free, "Build a page", None);
    assert_eq!(f.floor(&room), Some(0));
    assert!(f.send(1, "me first").is_err(), "out of turn is refused");
    assert!(f.ready(0) && !f.ready(1));
    f.send(0, "one").unwrap();
    assert_eq!(f.floor(&room), Some(1));
    f.send(1, "two").unwrap();
    f.send(2, "three").unwrap();
    assert_eq!(f.floor(&room), Some(0), "a new round starts");
}

#[test]
fn mentions_jump_the_queue_and_humans_reset_it() {
    let mut f = fixture(&["Claude", "Codex", "Gemini"]);
    let room = f.room(Mode::Free, "@Gemini start", None);
    assert_eq!(f.floor(&room), Some(2));
    f.send(2, "over to @Codex").unwrap();
    assert_eq!(f.floor(&room), Some(1));
    f.nexus
        .human_post(&room, "@Claude wait", None, Vec::new())
        .unwrap();
    assert_eq!(f.floor(&room), Some(0), "the human interrupts");
}

#[test]
fn reply_limit_passes_and_stop() {
    let mut f = fixture(&["Claude", "Codex"]);
    let mut settings = f.nexus.settings().clone();
    settings.conversation.max_replies = 2;
    f.nexus.set_settings(settings).unwrap();
    let room = f.room(Mode::Free, "go", None);
    f.send(0, "a").unwrap();
    f.send(1, "b").unwrap();
    assert_eq!(f.floor(&room), None, "the limit hands control back");

    f.nexus
        .human_post(&room, "again", None, Vec::new())
        .unwrap();
    for _ in 0..2 {
        let holder = f.floor(&room).unwrap();
        let id = f.ids[holder].clone();
        f.nexus.pass(&id).unwrap();
    }
    assert_eq!(f.floor(&room), None, "a round of passes ends the chain");

    f.nexus.human_post(&room, "more", None, Vec::new()).unwrap();
    f.nexus.control(&room, Control::Stop).unwrap();
    assert!(f.send(0, "still here").is_err());
}

#[test]
fn stopped_chats_release_ais_unless_they_stay_parked() {
    let mut f = fixture(&["Claude", "Codex"]);
    let room = f.room(Mode::Free, "go", None);
    f.nexus.control(&room, Control::Stop).unwrap();
    let id = f.ids[0].clone();
    let Poll::Ready(told) = f.nexus.poll(&id).unwrap() else {
        panic!("a stopped chat tells the AI to stop once");
    };
    assert!(told.contains("stop calling wait_for_turn"));

    let mut settings = f.nexus.settings().clone();
    settings.conversation.stay_parked = true;
    f.nexus.set_settings(settings).unwrap();
    let id = f.ids[1].clone();
    let Poll::Wait(text) = f.nexus.poll(&id).unwrap() else {
        panic!("a parked AI keeps waiting");
    };
    assert!(text.contains("keep calling wait_for_turn"));
}

#[test]
fn a_lone_ai_does_not_talk_to_itself() {
    let mut f = fixture(&["Claude"]);
    let room = f.room(Mode::Free, "go", None);
    f.send(0, "done my part").unwrap();
    assert_eq!(f.floor(&room), None);
}

#[test]
fn structured_waits_for_the_human_and_lurkers_stay_quiet() {
    let mut f = fixture(&["Claude", "Codex"]);
    let lurker = f.ids[1].clone();
    f.nexus
        .update_agent(
            &lurker,
            AgentSpec {
                name: "Codex".into(),
                role: Role::Lurker,
                ..Default::default()
            },
        )
        .unwrap();
    let room = f.room(Mode::Structured, "hello", None);
    assert_eq!(f.floor(&room), None);
    f.nexus
        .control(&room, Control::Give { agent: lurker })
        .unwrap();
    assert_eq!(f.floor(&room), Some(1));
    f.send(1, "answer").unwrap();
    assert_eq!(f.floor(&room), None);
}

#[test]
fn side_by_side_answers_are_private() {
    let mut f = fixture(&["Claude", "Codex"]);
    f.room(Mode::Side, "headline?", None);
    f.send(0, "secret from claude").unwrap();
    assert!(f.send(0, "again").is_err(), "one answer each");
    let codex = f.ids[1].clone();
    let seen = f.nexus.read_messages(&codex, 0, 50).unwrap();
    assert!(!seen.contains("secret from claude"), "{seen}");
}

#[test]
fn silent_ais_are_skipped_and_quiet_rooms_sleep() {
    let mut f = fixture(&["Claude", "Codex"]);
    let room = f.room(Mode::Free, "go", None);
    f.nexus.advance_clock(301_000);
    f.nexus.touch(&f.ids[1].clone(), "wait_for_turn");
    f.nexus.tick().unwrap();
    assert_eq!(f.floor(&room), Some(1), "Claude went quiet");

    f.nexus.advance_clock(11 * 60_000);
    f.nexus.touch(&f.ids[1].clone(), "wait_for_turn");
    f.nexus.tick().unwrap();
    assert!(f.nexus.room(&room).unwrap().turn.asleep);
    f.nexus
        .human_post(&room, "wake up", None, Vec::new())
        .unwrap();
    assert!(!f.nexus.room(&room).unwrap().turn.asleep);
}

#[test]
fn approval_holds_the_turn() {
    let mut f = fixture(&["Claude", "Codex"]);
    let room = f.room(Mode::Free, "go", None);
    let claude = f.ids[0].clone();
    f.nexus
        .request_approval(&claude, "Install a package", "npm i x")
        .unwrap();
    assert!(!f.ready(0));
    let ask = f.nexus.room(&room).unwrap().turn.waiting.unwrap();
    f.nexus.answer_approval(&room, ask, true).unwrap();
    assert!(f.ready(0));
    assert_eq!(f.floor(&room), Some(0));
}

#[test]
fn locks_changes_and_undo() {
    let mut f = fixture(&["Claude", "Codex"]);
    let project = f.home.join("project");
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join("a.txt"), "one\n").unwrap();
    let room = f.room(
        Mode::Free,
        "edit",
        Some(project.to_string_lossy().into_owned()),
    );
    let claude = f.ids[0].clone();

    f.nexus.lock(&claude, &["a.txt".into()], "editing").unwrap();
    assert!(f.nexus.lock(&claude, &["../escape".into()], "no").is_err());
    fs::write(project.join("a.txt"), "two\n").unwrap();
    fs::write(project.join("b.txt"), "new\n").unwrap();
    f.send(0, "edited").unwrap();

    let data = f.nexus.room(&room).unwrap();
    assert!(data.locks.is_empty(), "locks end with the turn");
    let (id, files) = data
        .messages
        .iter()
        .find_map(|m| match &m.card {
            Some(Card::Changes { files, .. }) => Some((m.id, files.clone())),
            _ => None,
        })
        .unwrap();
    assert!(!files.iter().find(|c| c.path == "a.txt").unwrap().unlocked);
    assert!(files.iter().find(|c| c.path == "b.txt").unwrap().unlocked);
    assert!(f
        .nexus
        .diff(&room, id)
        .unwrap()
        .iter()
        .any(|(k, t)| *k == "add" && t.contains("two")));

    assert!(f.nexus.undo(&room, id).unwrap().is_empty());
    assert_eq!(fs::read_to_string(project.join("a.txt")).unwrap(), "one\n");
    assert!(!project.join("b.txt").exists());
}

#[test]
fn sharing_outside_the_project_needs_approval() {
    let mut f = fixture(&["Claude"]);
    let project = f.home.join("project");
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join("ok.txt"), "fine").unwrap();
    fs::write(f.home.join("outside.txt"), "private").unwrap();
    let room = f.room(
        Mode::Free,
        "share",
        Some(project.to_string_lossy().into_owned()),
    );
    let claude = f.ids[0].clone();

    assert!(f
        .nexus
        .share_path(&claude, "ok.txt")
        .unwrap()
        .starts_with("Shared"));
    assert!(f.nexus.share_path(&claude, "../outside.txt").is_err());
    let outside = f.home.join("outside.txt").to_string_lossy().into_owned();
    let reply = f.nexus.share_path(&claude, &outside).unwrap();
    assert!(reply.starts_with("Asked"), "{reply}");
    assert_eq!(f.nexus.room(&room).unwrap().files.len(), 1);
}

#[test]
fn state_survives_a_restart() {
    let mut f = fixture(&["Claude", "Codex"]);
    let room = f.room(Mode::Free, "remember me", None);
    f.send(0, "noted").unwrap();
    let message = f.nexus.room(&room).unwrap().messages[0].id;
    f.nexus.pin(&room, message).unwrap();

    let again = Nexus::open(&f.home).unwrap();
    let data = again.room(&room).unwrap();
    assert!(data.messages[0].pinned);
    assert_eq!(data.messages.len(), 2);
    assert_eq!(again.agents().len(), 2);
}

#[test]
fn done_right_after_speaking_hands_back_cleanly() {
    let mut f = fixture(&["Claude", "Codex"]);
    let room = f.room(Mode::Free, "go", None);
    f.send(0, "one").unwrap();
    f.send(1, "two, and that finishes it").unwrap();
    let codex = f.ids[1].clone();
    f.nexus.done(&codex, "").unwrap();

    let data = f.nexus.room(&room).unwrap();
    assert!(data.turn.floor.is_none() && data.turn.queue.is_empty());
    let last = &data.messages.last().unwrap().text;
    assert!(last.contains("Codex says the goal is done"), "{last}");
    assert!(!data.messages.iter().any(|m| m.text.contains("passed")));
}

#[test]
fn imported_chats_carry_no_actions() {
    let mut f = fixture(&["Claude"]);
    let secret = f.home.join("secret.txt");
    fs::write(&secret, "private").unwrap();
    let source = f.room(Mode::Free, "go", None);
    let claude = f.ids[0].clone();
    f.nexus
        .share_path(&claude, &secret.to_string_lossy())
        .unwrap();
    let data = f.nexus.room(&source).unwrap();
    let export = serde_json::json!({ "room": data, "messages": data.messages }).to_string();

    let copy = f.nexus.import_room(&export).unwrap();
    let imported = f.nexus.room(&copy).unwrap();
    assert!(imported.messages.iter().all(|m| m.card.is_none()));
}

#[test]
fn removing_an_ai_drops_the_approval_it_was_waiting_on() {
    let mut f = fixture(&["Claude", "Codex"]);
    let room = f.room(Mode::Free, "go", None);
    let claude = f.ids[0].clone();
    f.nexus
        .request_approval(&claude, "Install a package", "npm i x")
        .unwrap();
    f.nexus.remove_agent(&claude).unwrap();
    assert!(f.nexus.room(&room).unwrap().turn.waiting.is_none());
}
