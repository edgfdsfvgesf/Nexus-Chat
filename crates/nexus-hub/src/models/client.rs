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

//! Talking to an OpenAI-compatible server: Ollama, LM Studio, OpenAI,
//! OpenRouter and most others speak this.

use nexus_core::model::ModelLink;
use reqwest::header::CONTENT_TYPE;
use reqwest::{redirect, Client, RequestBuilder, Response, Url};
use serde_json::{json, Value};
use std::time::Duration;

/// Local models on modest hardware can take a while.
const PATIENCE: Duration = Duration::from_secs(600);

/// A tool the model wants to run.
pub struct Call {
    pub id: String,
    pub name: String,
    pub arguments: Value,
}

pub struct Reply {
    pub text: String,
    pub calls: Vec<Call>,
    /// Tokens sent and received, when the server says.
    pub used: Option<(u64, u64)>,
}

impl Reply {
    /// This reply as it goes back into the conversation.
    pub fn as_message(&self) -> Value {
        let calls: Vec<Value> = self
            .calls
            .iter()
            .map(|c| {
                json!({
                    "id": c.id,
                    "type": "function",
                    "function": { "name": c.name, "arguments": c.arguments.to_string() },
                })
            })
            .collect();
        json!({ "role": "assistant", "content": self.text, "tool_calls": calls })
    }
}

fn on_this_computer(url: &Url) -> bool {
    matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
}

/// The address to call, refusing to send a key unprotected over a network.
pub fn endpoint(base: &str, path: &str, has_key: bool) -> Result<Url, String> {
    let url = Url::parse(&format!("{}/{path}", base.trim_end_matches('/')))
        .map_err(|_| "the server address is not a web address".to_owned())?;
    if has_key && url.scheme() != "https" && !on_this_computer(&url) {
        return Err("use https for a server with a key, so the key is not sent in the open".into());
    }
    Ok(url)
}

fn http(url: &Url) -> Result<Client, String> {
    let builder = Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(PATIENCE)
        // A redirect could carry the key somewhere else.
        .redirect(redirect::Policy::none());
    let builder = if on_this_computer(url) {
        builder.no_proxy()
    } else {
        builder
    };
    builder.build().map_err(|e| e.to_string())
}

/// Sends a request and turns a refusal into the reason for it.
async fn send(request: RequestBuilder, key: Option<&str>) -> Result<Response, String> {
    let request = match key {
        Some(key) => request.bearer_auth(key),
        None => request,
    };
    let response = request.send().await.map_err(|e| {
        if e.is_connect() {
            "nothing is answering at that address. Is the model server running?".to_owned()
        } else if e.is_timeout() {
            "it took too long to answer".to_owned()
        } else {
            "the request failed".to_owned()
        }
    })?;
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    let body: Value = response.json().await.unwrap_or(Value::Null);
    let said = body["error"]["message"]
        .as_str()
        .or_else(|| body["error"].as_str())
        .unwrap_or_default();
    let said: String = said.chars().take(200).collect();
    Err(format!("the server said {status}. {said}")
        .trim()
        .to_owned())
}

/// The names of the models the server offers.
pub async fn models(base: &str, key: Option<&str>) -> Result<Vec<String>, String> {
    let url = endpoint(base, "models", key.is_some())?;
    let response = send(http(&url)?.get(url), key).await?;
    let body: Value = response.json().await.unwrap_or(Value::Null);
    let mut names: Vec<String> = body["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| m["id"].as_str().map(str::to_owned))
        .collect();
    names.sort();
    Ok(names)
}

pub async fn complete(
    link: &ModelLink,
    key: Option<&str>,
    messages: &[Value],
    tools: &[Value],
    mut heard: impl FnMut(&str),
) -> Result<Reply, String> {
    let url = endpoint(&link.url, "chat/completions", key.is_some())?;
    let http = http(&url)?;
    let mut body = json!({ "model": link.name, "messages": messages });
    if !tools.is_empty() {
        body["tools"] = json!(tools);
    }
    body["stream"] = json!(true);
    body["stream_options"] = json!({ "include_usage": true });
    let response = match send(http.post(url.clone()).json(&body), key).await {
        // A server that cannot stream is asked for the whole answer at once.
        Err(reason) if reason.contains("stream") => {
            body["stream"] = json!(false);
            if let Some(map) = body.as_object_mut() {
                map.remove("stream_options");
            }
            send(http.post(url).json(&body), key).await?
        }
        other => other?,
    };
    let streamed = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("text/event-stream"));
    if streamed {
        return listen(response, &mut heard).await;
    }
    let body: Value = response.json().await.unwrap_or(Value::Null);
    let message = &body["choices"][0]["message"];
    if !message.is_object() {
        return Err("the server's answer was not in the expected shape".into());
    }
    let mut reply = read(message);
    reply.used = tokens(&body);
    Ok(reply)
}

/// Reads an answer that arrives a few words at a time.
async fn listen(mut response: Response, heard: &mut impl FnMut(&str)) -> Result<Reply, String> {
    let mut stream = Stream::default();
    let mut pending: Vec<u8> = Vec::new();
    loop {
        let chunk = response
            .chunk()
            .await
            .map_err(|_| "the answer was cut off".to_owned())?;
        let Some(chunk) = chunk else { break };
        pending.extend_from_slice(&chunk);
        // Only whole lines are read, so a letter split across two chunks is safe.
        while let Some(end) = pending.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = pending.drain(..=end).collect();
            if stream.line(&String::from_utf8_lossy(&line))? {
                heard(&visible(&stream.text));
            }
        }
    }
    stream.line(&String::from_utf8_lossy(&pending))?;
    stream.finish()
}

/// An answer being put together.
#[derive(Default)]
struct Stream {
    text: String,
    /// Each tool call as `(id, name, arguments so far)`.
    calls: Vec<(String, String, String)>,
    used: Option<(u64, u64)>,
    finished: bool,
}

impl Stream {
    /// Takes one line of the event stream. Says whether the text grew.
    fn line(&mut self, line: &str) -> Result<bool, String> {
        let Some(data) = line.trim().strip_prefix("data:") else {
            return Ok(false);
        };
        let data = data.trim();
        if data == "[DONE]" {
            self.finished = true;
            return Ok(false);
        }
        let Ok(value) = serde_json::from_str::<Value>(data) else {
            return Ok(false);
        };
        if let Some(said) = value["error"]["message"].as_str() {
            return Err(format!("the server said: {said}"));
        }
        self.used = tokens(&value).or(self.used);
        let choice = &value["choices"][0];
        if !choice["finish_reason"].is_null() {
            self.finished = true;
        }
        let delta = &choice["delta"];
        for (position, call) in delta["tool_calls"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            self.call(position, call);
        }
        let Some(more) = delta["content"].as_str().filter(|t| !t.is_empty()) else {
            return Ok(false);
        };
        self.text.push_str(more);
        Ok(true)
    }

    fn call(&mut self, position: usize, call: &Value) {
        let id = call["id"].as_str().unwrap_or_default();
        // Most servers number the parts of a call; a few send each call whole.
        let at = match call["index"].as_u64() {
            Some(index) => usize::try_from(index).unwrap_or(position),
            None => self
                .calls
                .iter()
                .position(|c| !id.is_empty() && c.0 == id)
                .unwrap_or(self.calls.len()),
        };
        // A runaway index must not grow the list without end.
        if at >= 64 {
            return;
        }
        if at >= self.calls.len() {
            self.calls.resize(at + 1, Default::default());
        }
        let entry = &mut self.calls[at];
        if !id.is_empty() {
            entry.0 = id.to_owned();
        }
        let function = &call["function"];
        if let Some(name) = function["name"].as_str() {
            if entry.1.is_empty() {
                entry.1 = name.to_owned();
            }
        }
        match &function["arguments"] {
            Value::String(part) => entry.2.push_str(part),
            Value::Null => {}
            whole => entry.2 = whole.to_string(),
        }
    }

    fn finish(self) -> Result<Reply, String> {
        if !self.finished && self.text.is_empty() && self.calls.is_empty() {
            return Err("the server's answer was not in the expected shape".into());
        }
        let calls = self
            .calls
            .into_iter()
            .enumerate()
            .filter(|(_, c)| !c.1.is_empty())
            .map(|(i, (id, name, arguments))| Call {
                id: if id.is_empty() {
                    format!("call_{i}")
                } else {
                    id
                },
                name,
                arguments: serde_json::from_str(&arguments).unwrap_or(Value::Null),
            })
            .collect();
        Ok(Reply {
            text: without_thinking(&self.text),
            calls,
            used: self.used,
        })
    }
}

fn tokens(body: &Value) -> Option<(u64, u64)> {
    let usage = &body["usage"];
    Some((
        usage["prompt_tokens"].as_u64()?,
        usage["completion_tokens"].as_u64()?,
    ))
}

/// The part of a half-written answer that the chat should show.
fn visible(text: &str) -> String {
    if text.trim_start().starts_with("<think>") && !text.contains("</think>") {
        return String::new();
    }
    without_thinking(text)
}

fn read(message: &Value) -> Reply {
    let calls = message["tool_calls"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(i, call)| {
            let function = &call["function"];
            // Most send the arguments as text, a few as an object.
            let arguments = match &function["arguments"] {
                Value::String(text) => serde_json::from_str(text).unwrap_or(Value::Null),
                other => other.clone(),
            };
            Some(Call {
                id: call["id"]
                    .as_str()
                    .map_or_else(|| format!("call_{i}"), str::to_owned),
                name: function["name"].as_str()?.to_owned(),
                arguments,
            })
        })
        .collect();
    Reply {
        text: without_thinking(message["content"].as_str().unwrap_or_default()),
        calls,
        used: None,
    }
}

/// Some local models put their reasoning in the reply itself.
fn without_thinking(text: &str) -> String {
    let answer = match text.rsplit_once("</think>") {
        Some((_, after)) => after,
        None => text,
    };
    answer.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_only_sent_protected() {
        assert!(endpoint("http://localhost:1234/v1", "models", true).is_ok());
        assert!(endpoint("https://api.example.com/v1", "models", true).is_ok());
        assert!(endpoint("http://192.168.1.20:11434/v1", "models", false).is_ok());
        assert!(endpoint("http://192.168.1.20:11434/v1", "models", true).is_err());
        assert!(endpoint("http://localhost.example.com/v1", "models", true).is_err());
    }

    #[test]
    fn reads_tool_calls_and_drops_reasoning() {
        let reply = read(&json!({
            "content": "<think>hmm</think>\nDone.",
            "tool_calls": [{ "function": { "name": "pass_turn", "arguments": "{}" } }],
        }));
        assert_eq!(reply.text, "Done.");
        assert_eq!(reply.calls[0].name, "pass_turn");
        assert_eq!(reply.calls[0].id, "call_0");
    }

    #[test]
    fn puts_a_streamed_answer_together() {
        let mut stream = Stream::default();
        for line in [
            r#"data: {"choices":[{"delta":{"content":"Look"}}]}"#,
            "",
            r#"data: {"choices":[{"delta":{"content":"ing."}}]}"#,
            r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"id":"a","function":{"name":"read_file","arguments":"{\"pa"}}]}}]}"#,
            r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"th\":\"x\"}"}}]},"finish_reason":"tool_calls"}]}"#,
            r#"data: {"choices":[],"usage":{"prompt_tokens":12,"completion_tokens":5}}"#,
            "data: [DONE]",
        ] {
            stream.line(line).unwrap();
        }
        let reply = stream.finish().unwrap();
        assert_eq!(reply.text, "Looking.");
        assert_eq!(reply.used, Some((12, 5)));
        assert_eq!(reply.calls.len(), 1);
        assert_eq!(reply.calls[0].name, "read_file");
        assert_eq!(reply.calls[0].arguments["path"], "x");
    }

    #[test]
    fn keeps_reasoning_off_the_screen_while_it_streams() {
        assert_eq!(visible("<think>let me see"), "");
        assert_eq!(visible("<think>let me see</think>\nYes"), "Yes");
        assert_eq!(visible("Yes"), "Yes");
    }
}
