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

//! Sends a shared or project file to the window, a piece at a time when asked,
//! so video and sound can be skipped through.

use axum::body::Body;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use nexus_core::files::mime_for;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// The most sent in answer to one request for part of a file.
const PIECE: u64 = 4 * 1024 * 1024;

/// The largest file sent in one go, so a huge one is never read into memory whole.
const WHOLE: u64 = 64 * 1024 * 1024;

pub fn send(
    path: &Path,
    name: &str,
    run: bool,
    headers: &HeaderMap,
) -> nexus_core::Result<Response> {
    let mut file = File::open(path)?;
    let total = file.metadata()?.len();
    let wanted = headers.get(header::RANGE).and_then(|v| v.to_str().ok());
    let (start, end, status) = match wanted.and_then(|v| range(v, total)) {
        Some((start, end)) => (
            start,
            end.min(start + PIECE - 1),
            StatusCode::PARTIAL_CONTENT,
        ),
        // A big file asked for whole is sent as its first piece, as a player would ask.
        None if total > WHOLE => (0, PIECE - 1, StatusCode::PARTIAL_CONTENT),
        None => (0, total.saturating_sub(1), StatusCode::OK),
    };
    let length = if total == 0 { 0 } else { end - start + 1 };
    let mut bytes = Vec::with_capacity(usize::try_from(length).unwrap_or_default());
    file.seek(SeekFrom::Start(start))?;
    file.take(length).read_to_end(&mut bytes)?;

    // Shared files come from AIs. A page among them may run its own script, but
    // sealed off: its own origin, no network, nothing of Nexus. The PDF viewer cannot work in a sandbox and needs no such limit.
    let page =
        name.to_ascii_lowercase().ends_with(".html") || name.to_ascii_lowercase().ends_with(".htm");
    let (mime, policy) = match mime_for(name) {
        _ if page && run => ("text/html; charset=utf-8", PAGE),
        "application/pdf" => ("application/pdf", "frame-ancestors 'self'"),
        "video/quicktime" => ("video/mp4", SEALED),
        media
            if ["image/", "video/", "audio/"]
                .iter()
                .any(|k| media.starts_with(k)) =>
        {
            (media, SEALED)
        }
        _ => ("text/plain; charset=utf-8", SEALED),
    };
    let safe: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || " ._-".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let mut response = (
        status,
        [
            (header::CONTENT_TYPE, mime.to_owned()),
            (
                header::CONTENT_DISPOSITION,
                format!("inline; filename=\"{safe}\""),
            ),
            (header::CONTENT_SECURITY_POLICY, policy.to_owned()),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
            (header::ACCEPT_RANGES, "bytes".to_owned()),
        ],
        Body::from(bytes),
    )
        .into_response();
    if status == StatusCode::PARTIAL_CONTENT {
        if let Ok(value) = format!("bytes {start}-{end}/{total}").parse() {
            response.headers_mut().insert(header::CONTENT_RANGE, value);
        }
    }
    Ok(response)
}

const SEALED: &str = "sandbox; default-src 'none'; style-src 'unsafe-inline'";
const PAGE: &str = "sandbox allow-scripts; default-src 'none'; script-src 'unsafe-inline'; \
                    style-src 'unsafe-inline'; img-src data: blob:; media-src data: blob:; \
                    font-src data:; frame-ancestors 'self'";

/// Reads a single `bytes=` range. Anything else gets the whole file.
fn range(value: &str, total: u64) -> Option<(u64, u64)> {
    let (from, to) = value.strip_prefix("bytes=")?.split_once('-')?;
    let last = total.checked_sub(1)?;
    let (start, end) = if from.is_empty() {
        (total.saturating_sub(to.parse().ok()?), last)
    } else {
        let end = if to.is_empty() {
            last
        } else {
            to.parse::<u64>().ok()?.min(last)
        };
        (from.parse().ok()?, end)
    };
    (start <= end).then_some((start, end))
}

#[cfg(test)]
mod tests {
    use super::range;

    #[test]
    fn ranges_stay_inside_the_file() {
        assert_eq!(range("bytes=0-", 10), Some((0, 9)));
        assert_eq!(range("bytes=2-5", 10), Some((2, 5)));
        assert_eq!(range("bytes=8-99", 10), Some((8, 9)));
        assert_eq!(range("bytes=-3", 10), Some((7, 9)));
        assert_eq!(range("bytes=12-", 10), None);
        assert_eq!(range("bytes=0-", 0), None);
        assert_eq!(range("lines=1-2", 10), None);
    }
}
