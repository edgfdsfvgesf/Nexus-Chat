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
use reqwest::{redirect, Client, RequestBuilder, Url};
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

async fn answer(request: RequestBuilder, key: Option<&str>) -> Result<Value, String> {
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
    let body: Value = response.json().await.unwrap_or(Value::Null);
    if status.is_success() {
        return Ok(body);
    }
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
    let body = answer(http(&url)?.get(url), key).await?;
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
) -> Result<Reply, String> {
    let url = endpoint(&link.url, "chat/completions", key.is_some())?;
    let mut body = json!({ "model": link.name, "messages": messages, "stream": false });
    if !tools.is_empty() {
        body["tools"] = json!(tools);
    }
    let body = answer(http(&url)?.post(url).json(&body), key).await?;
    let message = &body["choices"][0]["message"];
    if !message.is_object() {
        return Err("the server's answer was not in the expected shape".into());
    }
    Ok(read(message))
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
}
