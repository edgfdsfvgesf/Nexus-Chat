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

//! File types, path safety and the secret scanner.

use crate::{Error, Result};
use std::path::{Component, Path, PathBuf};

pub fn mime_for(name: &str) -> &'static str {
    let ext = name
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "md" => "text/markdown",
        "json" => "application/json",
        "zip" => "application/zip",
        "bmp" => "image/bmp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "ogv" => "video/ogg",
        "mkv" => "video/x-matroska",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" | "opus" => "audio/ogg",
        "m4a" => "audio/mp4",
        "aac" => "audio/aac",
        "flac" => "audio/flac",
        "glb" => "model/gltf-binary",
        "gltf" => "model/gltf+json",
        "stl" => "model/stl",
        "obj" => "model/obj",
        "ply" => "model/ply",
        "csv" => "text/csv",
        "exe" | "dll" | "bin" => "application/octet-stream",
        _ => "text/plain",
    }
}

/// Image types that vision models accept.
pub fn is_viewable_image(mime: &str) -> bool {
    matches!(
        mime,
        "image/png" | "image/jpeg" | "image/gif" | "image/webp"
    )
}

/// Keeps only the last path segment and drops characters Windows rejects.
pub fn safe_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let clean: String = base
        .chars()
        .filter(|c| !c.is_control() && !"<>:\"|?*".contains(*c))
        .take(120)
        .collect();
    match clean.trim().trim_matches('.') {
        "" => "file".to_owned(),
        _ => clean.trim().to_owned(),
    }
}

/// Resolves an existing file and refuses anything outside `root`, including
/// through `..` or links.
pub fn resolve_within(root: &Path, path: &str) -> Result<PathBuf> {
    let root = root.canonicalize()?;
    let wanted = Path::new(path);
    let full = if wanted.is_absolute() {
        wanted.to_path_buf()
    } else {
        root.join(wanted)
    };
    let full = full
        .canonicalize()
        .map_err(|_| Error::NotFound(format!("file {path}")))?;
    if full.starts_with(&root) {
        Ok(full)
    } else {
        Err(Error::Denied(format!(
            "{path} is outside the project folder"
        )))
    }
}

/// Normalises a lock path to a relative, forward-slash form. The file need not exist.
pub fn relative(path: &str) -> Result<String> {
    let mut parts = Vec::new();
    for component in Path::new(&path.replace('\\', "/")).components() {
        match component {
            Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
            Component::CurDir => {}
            _ => {
                return Err(Error::Invalid(format!(
                    "{path}: use a path relative to the project folder"
                )))
            }
        }
    }
    if parts.is_empty() {
        return Err(Error::Invalid("the path is empty".into()));
    }
    Ok(parts.join("/"))
}

/// Names that usually hold credentials.
pub fn looks_private(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let file = name.rsplit(['/', '\\']).next().unwrap_or_default();
    file == ".env"
        || file.starts_with(".env.")
        || file.starts_with("id_rsa")
        || file.starts_with("id_ed25519")
        || file.ends_with(".pem")
        || file.ends_with(".key")
        || file.ends_with(".pfx")
}

/// Warns when text contains something shaped like a key or token.
pub fn secret_warning(text: &str) -> Option<String> {
    const PREFIXES: [(&str, usize); 6] = [
        ("sk-", 24),
        ("ghp_", 30),
        ("github_pat_", 30),
        ("xoxb-", 20),
        ("AKIA", 20),
        ("AIza", 35),
    ];
    let found = text.contains("PRIVATE KEY-----")
        || text
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .any(|word| {
                PREFIXES
                    .iter()
                    .any(|(prefix, length)| word.len() >= *length && word.starts_with(prefix))
            });
    found.then(|| "This looks like it contains a key or password.".to_owned())
}
