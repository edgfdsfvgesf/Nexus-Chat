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

//! The interface's own API, plus sign-in checks and the bundled web files.

use crate::browser::Input;
use crate::models::{self, keys};
use crate::{connect, mcp, Hub};
use axum::body::{Body, Bytes};
use axum::extract::{DefaultBodyLimit, Path, Query, Request, State};
use axum::http::{header, HeaderValue, Method, StatusCode, Uri};
use axum::middleware::{self, Next};
use axum::response::sse::{self, KeepAlive, Sse};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use futures_util::stream;
use include_dir::{include_dir, Dir};
use nexus_core::engine::{AgentSpec, Control, NewRoom};
use nexus_core::model::{Room, TaskState, HUMAN};
use nexus_core::settings::Settings;
use nexus_core::Error;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::Arc;
use tokio::sync::broadcast::error::RecvError;

static UI: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../ui");

type Shared = State<Arc<Hub>>;
type Reply = Result<Json<Value>, ApiError>;

pub struct ApiError(Error);

impl From<Error> for ApiError {
    fn from(error: Error) -> Self {
        Self(error)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = match self.0 {
            Error::NotFound(_) => StatusCode::NOT_FOUND,
            Error::Invalid(_) => StatusCode::BAD_REQUEST,
            Error::Denied(_) => StatusCode::FORBIDDEN,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        (status, Json(json!({ "error": self.0.to_string() }))).into_response()
    }
}

fn ok() -> Reply {
    Ok(Json(json!({ "ok": true })))
}

pub fn router(hub: Arc<Hub>) -> Router {
    let api = Router::new()
        .route("/state", get(state))
        .route("/events", get(events))
        .route("/search", get(search))
        .route("/settings", put(save_settings))
        .route("/tunnel", post(tunnel))
        .route("/update", post(update))
        .route("/import", post(import))
        .route("/agents", post(add_agent))
        .route("/agents/revoke", post(revoke_all))
        .route("/models", post(find_models))
        .route("/agents/{agent}", put(update_agent).delete(remove_agent))
        .route("/agents/{agent}/token", post(new_token))
        .route("/agents/{agent}/connect", get(connect_info))
        .route("/rooms", post(create_room).delete(delete_all_rooms))
        .route("/rooms/{room}", get(room).delete(delete_room))
        .route("/rooms/{room}/messages", post(say))
        .route("/rooms/{room}/browser", get(browser).post(browse))
        .route("/rooms/{room}/browser/stream", get(watch))
        .route("/rooms/{room}/control", post(control))
        .route("/rooms/{room}/brief", put(brief))
        .route("/rooms/{room}/tasks", post(add_task))
        .route("/rooms/{room}/tasks/{task}", put(set_task))
        .route("/rooms/{room}/files", post(upload))
        .route("/rooms/{room}/files/{file}", get(download))
        .route("/rooms/{room}/export/{format}", get(export))
        .route("/rooms/{room}/messages/{id}/{action}", post(message_action))
        .route("/rooms/{room}/messages/{id}/diff", get(diff))
        .route("/rooms/{room}/messages/{id}/fork", post(fork))
        .layer(DefaultBodyLimit::max(520 * 1024 * 1024))
        .route_layer(middleware::from_fn_with_state(hub.clone(), signed_in));

    Router::new()
        .nest("/api", api)
        .route("/", get(index))
        .fallback(asset)
        .layer(middleware::from_fn_with_state(hub.clone(), local_only))
        .with_state(hub.clone())
        .merge(mcp::router(hub, false))
}

/// Refuses requests aimed at another host name (DNS rebinding) or sent by
/// another website.
async fn local_only(State(hub): Shared, request: Request, next: Next) -> Response {
    if !from_this_computer(&request, hub.port()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    next.run(request).await
}

fn from_this_computer(request: &Request, port: u16) -> bool {
    let allowed = |value: &str| {
        let value = value.strip_prefix("http://").unwrap_or(value);
        value == format!("127.0.0.1:{port}") || value == format!("localhost:{port}")
    };
    let header = |name| {
        request
            .headers()
            .get(name)
            .and_then(|v: &HeaderValue| v.to_str().ok())
    };
    header(header::HOST).is_some_and(allowed)
        && (request.method() == Method::GET || header(header::ORIGIN).is_none_or(allowed))
}

async fn signed_in(State(hub): Shared, request: Request, next: Next) -> Response {
    let headers = request.headers();
    let bearer = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));
    let cookie = headers
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| {
            v.split(';')
                .filter_map(|part| part.trim().strip_prefix("nexus_ui="))
                .next()
        });
    if [bearer, cookie]
        .into_iter()
        .flatten()
        .any(|k| k == hub.ui_key)
    {
        next.run(request).await
    } else {
        let body =
            json!({ "error": "Not signed in. Open Nexus from the app or its printed link." });
        (StatusCode::UNAUTHORIZED, Json(body)).into_response()
    }
}

async fn index(State(hub): Shared, Query(query): Query<HashMap<String, String>>) -> Response {
    let Some(key) = query.get("key") else {
        return file("index.html");
    };
    if *key != hub.ui_key {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let cookie = format!("nexus_ui={key}; HttpOnly; SameSite=Strict; Path=/; Max-Age=31536000");
    // The app asks for the start-up animation on its first window.
    let next = if query.contains_key("intro") {
        "/?intro"
    } else {
        "/"
    };
    ([(header::SET_COOKIE, cookie)], Redirect::to(next)).into_response()
}

async fn asset(uri: Uri) -> Response {
    file(uri.path().trim_start_matches('/'))
}

/// A file of the web interface. `NEXUS_UI_DIR` serves it from disk while developing.
fn file(path: &str) -> Response {
    let bytes = match std::env::var_os("NEXUS_UI_DIR") {
        Some(dir) => nexus_core::files::resolve_within(dir.as_ref(), path)
            .ok()
            .and_then(|full| std::fs::read(full).ok()),
        None => UI.get_file(path).map(|f| f.contents().to_vec()),
    };
    let Some(bytes) = bytes else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mime = match path.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("ico") => "image/x-icon",
        _ => nexus_core::files::mime_for(path),
    };
    (
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, "no-cache"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (
                header::CONTENT_SECURITY_POLICY,
                "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; \
                 connect-src 'self' ipc: http://ipc.localhost; frame-ancestors 'none'",
            ),
        ],
        bytes,
    )
        .into_response()
}

async fn state(State(hub): Shared) -> Json<Value> {
    let tunnel = hub.tunnel.status();
    let update = hub.updates.state();
    let port = hub.port();
    let data_dir = hub.root().display().to_string();
    Json(hub.with(|nexus| {
        let mut rooms: Vec<&Room> = nexus.rooms().collect();
        rooms.sort_by_key(|r| std::cmp::Reverse(r.turn.last_activity.max(r.created)));
        let rooms: Vec<Value> = rooms
            .into_iter()
            .map(|r| {
                json!({
                    "id": r.id,
                    "title": r.title,
                    "mode": r.mode,
                    "members": r.members,
                    "updated": r.turn.last_activity.max(r.created),
                    "messages": r.messages.len(),
                    "waiting": r.turn.waiting.is_some(),
                    "floor": r.turn.floor,
                })
            })
            .collect();
        // Tokens are only handed out by the connect screen.
        let agents: Vec<Value> = nexus
            .agents()
            .iter()
            .map(|a| {
                let mut value = json!(a);
                if let Some(map) = value.as_object_mut() {
                    map.remove("token");
                    if a.model.is_some() {
                        map.insert("has_key".into(), json!(keys::get(&a.id).is_some()));
                    }
                }
                value
            })
            .collect();
        json!({
            "version": env!("CARGO_PKG_VERSION"),
            "port": port,
            "dataDir": data_dir,
            "settings": nexus.settings(),
            "agents": agents,
            "presence": nexus.presence(),
            "rooms": rooms,
            "tunnel": tunnel,
            "update": update,
        })
    }))
}

/// Live updates for the interface.
async fn events(
    State(hub): Shared,
) -> Sse<impl stream::Stream<Item = Result<sse::Event, Infallible>>> {
    let updates = stream::unfold(hub.subscribe(), |mut receiver| async move {
        let data = match receiver.recv().await {
            Ok(event) => serde_json::to_string(&event).unwrap_or_default(),
            // Fell behind: the interface should fetch everything again.
            Err(RecvError::Lagged(_)) => r#"{"type":"reload"}"#.to_owned(),
            Err(RecvError::Closed) => return None,
        };
        Some((Ok(sse::Event::default().data(data)), receiver))
    });
    Sse::new(updates).keep_alive(KeepAlive::default())
}

async fn search(State(hub): Shared, Query(query): Query<HashMap<String, String>>) -> Json<Value> {
    let needle = query.get("q").map_or("", |q| q.trim()).to_lowercase();
    if needle.is_empty() {
        return Json(json!([]));
    }
    Json(hub.with(|nexus| {
        let hits: Vec<Value> = nexus
            .rooms()
            .flat_map(|room| {
                let needle = &needle;
                room.messages
                    .iter()
                    .rev()
                    .filter(move |m| m.text.to_lowercase().contains(needle))
                    .take(5)
                    .map(move |m| {
                        json!({
                            "room": room.id,
                            "title": room.title,
                            "id": m.id,
                            "author": m.author,
                            "text": m.text.chars().take(160).collect::<String>(),
                        })
                    })
            })
            .take(30)
            .collect();
        json!(hits)
    }))
}

async fn save_settings(State(hub): Shared, Json(settings): Json<Settings>) -> Reply {
    let browser = settings.browser.enabled;
    hub.with(|n| n.set_settings(settings))?;
    if !browser {
        hub.browser.shut(&hub).await;
    }
    ok()
}

async fn browser(State(hub): Shared, Path(room): Path<String>) -> Reply {
    hub.with(|n| n.room(&room).map(|_| ()))?;
    Ok(Json(json!({
        "available": hub.browser.available(),
        "page": hub.browser.page(&room),
    })))
}

async fn browse(State(hub): Shared, Path(room): Path<String>, Json(input): Json<Input>) -> Reply {
    hub.with(|n| {
        if !n.settings().browser.enabled {
            return Err(Error::Denied(
                "the browser is turned off in Settings".into(),
            ));
        }
        n.room(&room).map(|_| ())
    })?;
    hub.browser.input(&hub, &room, input).await?;
    ok()
}

/// The live picture of a chat's page, one JPEG per event.
async fn watch(
    State(hub): Shared,
    Path(room): Path<String>,
) -> Result<Sse<impl stream::Stream<Item = Result<sse::Event, Infallible>>>, ApiError> {
    let (now, frames) = hub.browser.watch(&room).await?;
    let pictures = stream::unfold((Some(now), frames), |(first, mut frames)| async move {
        let data = match first {
            Some(data) => data,
            None => loop {
                match frames.recv().await {
                    Ok(data) => break data.to_string(),
                    // A slow window only needs the newest picture.
                    Err(RecvError::Lagged(_)) => {}
                    Err(RecvError::Closed) => return None,
                }
            },
        };
        Some((Ok(sse::Event::default().data(data)), (None, frames)))
    });
    Ok(Sse::new(pictures).keep_alive(KeepAlive::default()))
}

#[derive(Deserialize)]
struct Toggle {
    on: bool,
}

async fn tunnel(State(hub): Shared, Json(toggle): Json<Toggle>) -> Reply {
    if toggle.on {
        crate::tunnel::start(hub.clone())
            .await
            .map_err(|e| Error::Invalid(e.to_string()))?;
    } else {
        hub.tunnel.stop();
    }
    Ok(Json(json!(hub.tunnel.status())))
}

async fn update(State(hub): Shared) -> Reply {
    hub.updates.ask();
    ok()
}

async fn import(State(hub): Shared, body: String) -> Reply {
    let id = hub.with(|n| n.import_room(&body))?;
    Ok(Json(json!({ "id": id })))
}

/// An AI as the interface sends it. The key goes to the credential store, not
/// into the AI's record.
#[derive(Deserialize)]
struct AgentForm {
    #[serde(flatten)]
    spec: AgentSpec,
    key: Option<String>,
}

/// The typed key, if there is one, once it is safe to send to that server.
fn new_key(form: &AgentForm) -> Result<Option<String>, Error> {
    let key = form.key.as_deref().map(str::trim).filter(|k| !k.is_empty());
    if let (Some(_), Some(link)) = (key, &form.spec.model) {
        models::endpoint(&link.url, "models", true).map_err(Error::Invalid)?;
    }
    Ok(key.map(str::to_owned))
}

async fn add_agent(State(hub): Shared, Json(form): Json<AgentForm>) -> Reply {
    let key = new_key(&form)?;
    let agent = hub.with(|n| n.add_agent(form.spec))?;
    if let Some(key) = key {
        keys::set(&agent.id, &key)?;
    }
    Ok(Json(json!({ "id": agent.id })))
}

async fn update_agent(
    State(hub): Shared,
    Path(agent): Path<String>,
    Json(form): Json<AgentForm>,
) -> Reply {
    let key = new_key(&form)?;
    let server = |hub: &Hub| {
        hub.with(|n| {
            n.agent(&agent)
                .map(|a| a.model.as_ref().map(|m| m.url.clone()))
        })
    };
    let before = server(&hub)?;
    hub.with(|n| n.update_agent(&agent, form.spec))?;
    // A saved key belongs to the server it was typed for.
    if before != server(&hub)? {
        keys::forget(&agent);
    }
    if let Some(key) = key {
        keys::set(&agent, &key)?;
    }
    ok()
}

#[derive(Deserialize)]
struct Server {
    url: String,
    key: Option<String>,
    /// An AI whose saved key may be used, if the address is still its own.
    agent: Option<String>,
}

async fn find_models(State(hub): Shared, Json(server): Json<Server>) -> Reply {
    let url = server.url.trim().trim_end_matches('/').to_owned();
    let typed = server.key.filter(|k| !k.trim().is_empty());
    let saved = server.agent.filter(|id| {
        hub.with(|n| {
            n.agent(id)
                .is_ok_and(|a| a.model.as_ref().is_some_and(|m| m.url == url))
        })
    });
    let key = typed.or_else(|| saved.and_then(|id| keys::get(&id)));
    let found = models::models(&url, key.as_deref().map(str::trim))
        .await
        .map_err(Error::Invalid)?;
    Ok(Json(json!({ "models": found })))
}

async fn remove_agent(State(hub): Shared, Path(agent): Path<String>) -> Reply {
    hub.with(|n| n.remove_agent(&agent))?;
    keys::forget(&agent);
    ok()
}

async fn revoke_all(State(hub): Shared) -> Reply {
    hub.with(|n| n.revoke_all())?;
    ok()
}

async fn new_token(State(hub): Shared, Path(agent): Path<String>) -> Reply {
    hub.with(|n| n.new_token(&agent))?;
    ok()
}

async fn connect_info(State(hub): Shared, Path(agent): Path<String>) -> Reply {
    let public = hub.tunnel.status().url;
    let port = hub.port();
    let info = hub.with(|n| {
        n.agent(&agent)
            .map(|a| connect::guide(a, port, public.as_deref()))
    })?;
    Ok(Json(json!(info)))
}

async fn create_room(State(hub): Shared, Json(spec): Json<NewRoom>) -> Reply {
    let id = hub.with(|n| n.create_room(spec))?;
    Ok(Json(json!({ "id": id })))
}

async fn delete_all_rooms(State(hub): Shared) -> Reply {
    hub.browser.shut(&hub).await;
    hub.with(|n| {
        let ids: Vec<String> = n.rooms().map(|r| r.id.clone()).collect();
        ids.iter().try_for_each(|id| n.delete_room(id))
    })?;
    ok()
}

async fn room(State(hub): Shared, Path(room): Path<String>) -> Reply {
    let value = hub.with(|n| {
        n.room(&room)
            .map(|r| json!({ "room": r, "messages": r.messages }))
    })?;
    Ok(Json(value))
}

async fn delete_room(State(hub): Shared, Path(room): Path<String>) -> Reply {
    hub.with(|n| n.delete_room(&room))?;
    hub.browser.close(&hub, &room).await;
    ok()
}

#[derive(Deserialize)]
struct Say {
    text: String,
    #[serde(default)]
    reply_to: Option<u64>,
    #[serde(default)]
    attachments: Vec<String>,
}

async fn say(State(hub): Shared, Path(room): Path<String>, Json(say): Json<Say>) -> Reply {
    let id = hub.with(|n| n.human_post(&room, &say.text, say.reply_to, say.attachments))?;
    Ok(Json(json!({ "id": id })))
}

async fn control(
    State(hub): Shared,
    Path(room): Path<String>,
    Json(action): Json<Control>,
) -> Reply {
    hub.with(|n| n.control(&room, action))?;
    ok()
}

#[derive(Deserialize)]
struct Text {
    text: String,
}

async fn brief(State(hub): Shared, Path(room): Path<String>, Json(body): Json<Text>) -> Reply {
    hub.with(|n| n.set_brief(&room, &body.text))?;
    ok()
}

#[derive(Deserialize)]
struct NewTask {
    title: String,
    #[serde(default)]
    owner: Option<String>,
}

async fn add_task(
    State(hub): Shared,
    Path(room): Path<String>,
    Json(task): Json<NewTask>,
) -> Reply {
    let id = hub.with(|n| n.add_task(&room, &task.title, task.owner))?;
    Ok(Json(json!({ "id": id })))
}

#[derive(Deserialize)]
struct TaskChange {
    /// Missing removes the task.
    state: Option<TaskState>,
}

async fn set_task(
    State(hub): Shared,
    Path((room, task)): Path<(String, u64)>,
    Json(change): Json<TaskChange>,
) -> Reply {
    hub.with(|n| n.set_task(&room, task, change.state))?;
    ok()
}

async fn upload(
    State(hub): Shared,
    Path(room): Path<String>,
    Query(query): Query<HashMap<String, String>>,
    body: Bytes,
) -> Reply {
    let name = query.get("name").map_or("file", String::as_str);
    let meta = hub.with(|n| n.add_file(&room, name, HUMAN, &body))?;
    Ok(Json(json!(meta)))
}

/// Shared files come from AIs, so they are never allowed to run as a page.
async fn download(
    State(hub): Shared,
    Path((room, file)): Path<(String, String)>,
) -> Result<Response, ApiError> {
    let (meta, bytes) = hub.with(|n| n.file_bytes(&room, &file))?;
    let image = meta.mime.starts_with("image/");
    let mime = if image || meta.mime == "application/pdf" {
        meta.mime.clone()
    } else {
        "text/plain; charset=utf-8".to_owned()
    };
    let name: String = meta
        .name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || " ._-".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    Ok((
        [
            (header::CONTENT_TYPE, mime),
            (
                header::CONTENT_DISPOSITION,
                format!("inline; filename=\"{name}\""),
            ),
            (
                header::CONTENT_SECURITY_POLICY,
                "sandbox; default-src 'none'; style-src 'unsafe-inline'".to_owned(),
            ),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
        ],
        Body::from(bytes),
    )
        .into_response())
}

async fn export(
    State(hub): Shared,
    Path((room, format)): Path<(String, String)>,
) -> Result<Response, ApiError> {
    let (body, mime, ext) = hub.with(|n| -> nexus_core::Result<_> {
        match format.as_str() {
            "md" => Ok((n.export_markdown(&room)?, "text/markdown", "md")),
            "json" => {
                let data = n.room(&room)?;
                let value = json!({ "room": data, "messages": data.messages });
                Ok((
                    serde_json::to_string_pretty(&value)?,
                    "application/json",
                    "json",
                ))
            }
            _ => Err(Error::Invalid("export as md or json".into())),
        }
    })?;
    let headers = [
        (header::CONTENT_TYPE, format!("{mime}; charset=utf-8")),
        (
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"nexus-chat-{room}.{ext}\""),
        ),
    ];
    Ok((headers, body).into_response())
}

async fn diff(State(hub): Shared, Path((room, id)): Path<(String, u64)>) -> Reply {
    let lines = hub.with(|n| n.diff(&room, id))?;
    Ok(Json(json!(lines)))
}

async fn fork(State(hub): Shared, Path((room, id)): Path<(String, u64)>) -> Reply {
    let copy = hub.with(|n| n.fork(&room, id))?;
    Ok(Json(json!({ "id": copy })))
}

async fn message_action(
    State(hub): Shared,
    Path((room, id, action)): Path<(String, u64, String)>,
    body: Bytes,
) -> Reply {
    let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let reply = hub.with(|n| -> nexus_core::Result<Value> {
        match action.as_str() {
            "approval" => {
                let allow = body["allow"].as_bool().unwrap_or(false);
                n.answer_approval(&room, id, allow)?;
            }
            "react" => n.react(&room, id)?,
            "pin" => n.pin(&room, id)?,
            "vote" => {
                let option = body["option"].as_u64().unwrap_or(u64::MAX);
                n.vote(
                    &room,
                    id,
                    usize::try_from(option).unwrap_or(usize::MAX),
                    HUMAN,
                )?;
            }
            "undo" => return Ok(json!({ "skipped": n.undo(&room, id)? })),
            _ => return Err(Error::NotFound("that action".into())),
        }
        Ok(json!({ "ok": true }))
    })?;
    Ok(Json(reply))
}

#[cfg(test)]
mod tests {
    use super::UI;

    /// WebKit only reads Ogg from Safari 18.4, so older Macs need another kind.
    #[test]
    fn every_sound_also_ships_as_mp3() {
        let sounds = UI.get_dir("sounds").expect("sounds");
        let mut checked = 0;
        for ogg in sounds.files() {
            if ogg.path().extension().is_some_and(|kind| kind == "ogg") {
                let mp3 = ogg.path().with_extension("mp3");
                assert!(UI.get_file(&mp3).is_some(), "{}", mp3.display());
                checked += 1;
            }
        }
        assert!(checked > 0);
    }
}
