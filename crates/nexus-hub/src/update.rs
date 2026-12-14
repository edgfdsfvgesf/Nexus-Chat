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

//! Where the desktop app's updater has got to. The app does the work; the hub
//! only carries the news to the interface and the button press back.

use crate::{lock, Hub};
use nexus_core::engine::Event;
use serde::Serialize;
use std::sync::Mutex;
use tokio::sync::mpsc;

/// A chat that moved this recently is not worth interrupting.
const QUIET_MS: u64 = 120_000;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum Update {
    /// Nothing is looking, for example when run from the command line.
    #[default]
    Off,
    Checking,
    Current,
    /// Found, and waiting for a quiet moment or a click.
    Available {
        version: String,
    },
    Installing {
        version: String,
        percent: u8,
    },
    Failed,
}

pub(crate) struct Updates {
    state: Mutex<Update>,
    ask: mpsc::UnboundedSender<()>,
    asked: Mutex<Option<mpsc::UnboundedReceiver<()>>>,
}

impl Default for Updates {
    fn default() -> Self {
        let (ask, asked) = mpsc::unbounded_channel();
        Self {
            state: Mutex::default(),
            ask,
            asked: Mutex::new(Some(asked)),
        }
    }
}

impl Updates {
    pub(crate) fn state(&self) -> Update {
        lock(&self.state).clone()
    }

    pub(crate) fn ask(&self) {
        // Nobody listening means there is no updater.
        let _ = self.ask.send(());
    }
}

impl Hub {
    pub fn set_update(&self, next: Update) {
        let changed = {
            let mut state = lock(&self.updates.state);
            let changed = *state != next;
            *state = next;
            changed
        };
        if changed {
            self.announce(Event::Update);
        }
    }

    /// The person's "update now" presses. There is one listener: the app.
    pub fn update_requests(&self) -> Option<mpsc::UnboundedReceiver<()>> {
        lock(&self.updates.asked).take()
    }

    /// Whether restarting now would cut into a conversation.
    pub fn busy(&self) -> bool {
        self.with(|n| {
            let now = n.now();
            n.rooms().any(|room| {
                let turn = &room.turn;
                !turn.stopped
                    && !turn.asleep
                    && (turn.floor.is_some()
                        || turn.waiting.is_some()
                        || (turn.last_human > 0
                            && now.saturating_sub(turn.last_activity) < QUIET_MS))
            })
        })
    }
}
