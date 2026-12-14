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

//! API keys for model servers. They live in the system's credential store,
//! never in Nexus's own files, and are never sent back to the interface.

use keyring::Entry;
use nexus_core::{Error, Result};

const SERVICE: &str = "Nexus model key";

fn entry(agent: &str) -> Result<Entry> {
    Entry::new(SERVICE, agent)
        .map_err(|e| Error::Invalid(format!("the credential store is not available: {e}")))
}

pub fn get(agent: &str) -> Option<String> {
    entry(agent).ok()?.get_password().ok()
}

pub fn set(agent: &str, key: &str) -> Result<()> {
    entry(agent)?
        .set_password(key)
        .map_err(|e| Error::Invalid(format!("the key could not be saved: {e}")))
}

pub fn forget(agent: &str) {
    if let Ok(entry) = entry(agent) {
        // There may be nothing to delete.
        let _ = entry.delete_credential();
    }
}
