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

//! Web search for the chat's browser.
//!
//! Search sites give an automated browser weak results or turn it away, so
//! words go to search services that are made to be called by AIs. They are
//! tried in turn until one answers, and the answer is shown as a page of our own.
//!
//! The words searched for leave this computer for whichever service answers.
//! Nothing else is sent with them.

use super::encoded;
use crate::lock;
use serde_json::{json, Value};
use std::fmt::Write as _;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Where result pages appear to live. The name can never exist on the internet;
/// the browser is answered before anything is sent.
pub const RESULTS: &str = "https://search.nexus.invalid/";
/// Most results shown.
const SHOWN: usize = 8;
/// Characters of each result's summary.
const SUMMARY: usize = 360;
const PATIENCE: Duration = Duration::from_secs(12);
/// A service that just failed is asked after the others for this long.
const REST: Duration = Duration::from_secs(60);

#[derive(Debug, PartialEq, Eq)]
pub struct Hit {
    pub title: String,
    pub url: String,
    pub summary: String,
}

#[derive(Debug)]
pub struct Found {
    pub source: &'static str,
    pub hits: Vec<Hit>,
    /// Something the person should know, such as a key that was refused.
    pub note: Option<&'static str>,
}

#[derive(Debug, Clone, Copy)]
enum Service {
    Exa,
    Parallel,
    Firecrawl,
}

/// Best first.
const SERVICES: [Service; 3] = [Service::Exa, Service::Parallel, Service::Firecrawl];

impl Service {
    fn name(self) -> &'static str {
        match self {
            Self::Exa => "Exa",
            Self::Parallel => "Parallel",
            Self::Firecrawl => "Firecrawl",
        }
    }

    fn address(self) -> &'static str {
        match self {
            Self::Exa => "https://mcp.exa.ai/mcp",
            Self::Parallel => "https://mcp.parallel.ai/mcp",
            Self::Firecrawl => "https://api.firecrawl.dev/v2/search",
        }
    }

    /// What to send to ask this service for `words`.
    fn question(self, words: &str) -> Value {
        let call = |tool: &str, arguments: Value| {
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                    "params": { "name": tool, "arguments": arguments } })
        };
        match self {
            Self::Exa => call(
                "web_search_exa",
                json!({ "query": words, "numResults": SHOWN }),
            ),
            Self::Parallel => call(
                "web_search",
                json!({ "objective": words, "search_queries": [words] }),
            ),
            Self::Firecrawl => json!({ "query": words, "limit": SHOWN }),
        }
    }

    fn read(self, reply: &str) -> Result<Vec<Hit>, String> {
        let body = message(reply).ok_or("the reply was not understood")?;
        if let Some(error) = body["error"]["message"].as_str() {
            return Err(error.into());
        }
        let result = &body["result"];
        if result["isError"] == true {
            return Err(result["content"][0]["text"]
                .as_str()
                .unwrap_or("the search failed")
                .into());
        }
        let hits = match self {
            Self::Exa => result["content"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|c| c["text"].as_str())
                .flat_map(listed)
                .collect(),
            Self::Parallel => entries(&result["structuredContent"]["results"], "excerpts"),
            Self::Firecrawl => entries(&body["data"]["web"], "description"),
        };
        Ok(tidy(hits))
    }
}

/// The JSON in a reply, which may arrive as a stream of events.
fn message(reply: &str) -> Option<Value> {
    if reply.trim_start().starts_with('{') {
        return serde_json::from_str(reply).ok();
    }
    reply
        .lines()
        .filter_map(|line| line.strip_prefix("data:"))
        .filter_map(|data| serde_json::from_str::<Value>(data.trim()).ok())
        .find(|v| v.get("result").is_some() || v.get("error").is_some())
}

/// Results given as a list of objects. The summary is a text or a list of texts.
fn entries(list: &Value, summary: &str) -> Vec<Hit> {
    list.as_array()
        .into_iter()
        .flatten()
        .map(|entry| {
            let text = &entry[summary];
            Hit {
                title: entry["title"].as_str().unwrap_or_default().into(),
                url: entry["url"].as_str().unwrap_or_default().into(),
                summary: match text.as_array() {
                    Some(parts) => parts
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(" "),
                    None => text.as_str().unwrap_or_default().into(),
                },
            }
        })
        .collect()
}

/// Results written out as text, each starting with a `Title:` and a `URL:` line.
fn listed(text: &str) -> Vec<Hit> {
    let lines: Vec<&str> = text.lines().collect();
    let mut hits: Vec<Hit> = Vec::new();
    let mut in_summary = false;
    for (at, line) in lines.iter().enumerate() {
        let url = lines
            .get(at + 1)
            .and_then(|next| next.strip_prefix("URL: "));
        if let (Some(title), Some(url)) = (line.strip_prefix("Title: "), url) {
            hits.push(Hit {
                title: title.into(),
                url: url.trim().into(),
                summary: String::new(),
            });
            in_summary = false;
        } else if line.starts_with("Highlights:") {
            in_summary = true;
        } else if in_summary && *line != "---" {
            if let Some(hit) = hits.last_mut() {
                hit.summary.push_str(line);
                hit.summary.push(' ');
            }
        }
    }
    hits
}

/// One short paragraph without the page's own markup.
fn short(text: &str) -> String {
    let joined = text
        .split_whitespace()
        .filter(|word| !word.chars().all(|c| "#*-|=_>`".contains(c)))
        .collect::<Vec<_>>()
        .join(" ");
    if joined.chars().count() <= SUMMARY {
        return joined;
    }
    let cut: String = joined.chars().take(SUMMARY).collect();
    let cut = cut.rsplit_once(' ').map_or(cut.as_str(), |(head, _)| head);
    format!("{cut}…")
}

/// Web addresses only, each once, and no more than are shown.
fn tidy(hits: Vec<Hit>) -> Vec<Hit> {
    let mut seen = std::collections::HashSet::new();
    hits.into_iter()
        .filter(|hit| hit.url.starts_with("https://") || hit.url.starts_with("http://"))
        .filter(|hit| seen.insert(hit.url.clone()))
        .take(SHOWN)
        .map(|hit| Hit {
            title: match short(&hit.title) {
                title if title.is_empty() => hit.url.clone(),
                title => title,
            },
            summary: short(&hit.summary),
            url: hit.url,
        })
        .collect()
}

#[derive(Default)]
pub struct Search {
    client: reqwest::Client,
    /// When each service last failed.
    failed: Mutex<[Option<Instant>; SERVICES.len()]>,
}

impl Search {
    async fn ask(&self, service: Service, words: &str, key: &str) -> Result<Vec<Hit>, String> {
        let mut request = self
            .client
            .post(service.address())
            .timeout(PATIENCE)
            .header("accept", "application/json, text/event-stream")
            .header("user-agent", concat!("Nexus/", env!("CARGO_PKG_VERSION")))
            .json(&service.question(words));
        if matches!(service, Service::Exa) && !key.is_empty() {
            request = request.header("x-api-key", key);
        }
        let reply = request.send().await.map_err(|e| e.to_string())?;
        let status = reply.status();
        if !status.is_success() {
            return Err(format!("it answered {status}"));
        }
        service.read(&reply.text().await.map_err(|e| e.to_string())?)
    }

    /// The first useful answer, or `None` when no service gave one.
    pub async fn find(&self, words: &str, key: &str) -> Option<Found> {
        let mut order = SERVICES;
        {
            let failed = lock(&self.failed);
            order.sort_by_key(|s| failed[*s as usize].is_some_and(|at| at.elapsed() < REST));
        }
        let mut note = None;
        for service in order {
            let answer = self.ask(service, words, key).await;
            lock(&self.failed)[service as usize] = answer.is_err().then(Instant::now);
            match answer {
                Ok(hits) if !hits.is_empty() => {
                    return Some(Found {
                        source: service.name(),
                        hits,
                        note,
                    })
                }
                Ok(_) => {}
                Err(error) => {
                    tracing::warn!("search with {} failed: {error}", service.name());
                    if matches!(service, Service::Exa) && !key.is_empty() && error.contains("401") {
                        note = Some("Your search key was refused. Check it in Settings.");
                    }
                }
            }
        }
        None
    }
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The address of the result page for `words`.
pub fn address(words: &str) -> String {
    format!("{RESULTS}?q={}", encoded(words))
}

/// The result page. It runs nothing and loads nothing.
pub fn page(words: &str, found: &Found) -> String {
    let words = escaped(words);
    let mut body = String::new();
    for hit in &found.hits {
        let url = escaped(&hit.url);
        let _ = write!(
            body,
            "<article><h2><a href=\"{url}\">{}</a></h2><cite>{url}</cite><p>{}</p></article>",
            escaped(&hit.title),
            escaped(&hit.summary),
        );
    }
    let note = found
        .note
        .map(|note| format!("<p class=\"note\">{note}</p>"))
        .unwrap_or_default();
    format!(
        "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\">\
         <meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'\">\
         <title>{words} - search</title><style>\
         body{{margin:0;padding:36px 48px 60px;background:#0c0c0e;color:#e7e7ea;\
         font:16px/1.55 'Segoe UI Variable Text','Segoe UI',system-ui,sans-serif}}\
         main{{max-width:820px}}h1{{font-size:24px;font-weight:600;margin:0 0 4px}}\
         .from,.note{{color:#8d8d96;font-size:13px;margin:0 0 30px}}.note{{color:#ffcf7d}}\
         article{{margin:0 0 26px}}h2{{font-size:19px;font-weight:600;margin:0}}\
         a{{color:#e7e7ea;text-decoration:none}}a:hover{{text-decoration:underline}}\
         cite{{display:block;color:#8d8d96;font-style:normal;font-size:13px;overflow-wrap:anywhere}}\
         article p{{margin:4px 0 0;color:#b9b9c1;font-size:15px}}</style>\
         <main><h1>{words}</h1><p class=\"from\">Results from {}</p>{note}{body}</main></html>",
        found.source,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_service_reply_is_read() {
        let exa = "event: message\ndata: {\"result\":{\"content\":[{\"type\":\"text\",\"text\":\
            \"Title: One\\nURL: https://a.test/1\\nPublished: N/A\\nHighlights:\\n# Head\\nfirst\\n\\n---\\n\\n\
            Title: Two\\nURL: https://a.test/2\\nHighlights:\\nsecond\"}]},\"id\":1}\n";
        let hits = Service::Exa.read(exa).unwrap();
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].summary, "Head first");
        assert_eq!(hits[1].title, "Two");

        let parallel = r#"{"result":{"structuredContent":{"results":[
            {"url":"https://a.test/p","title":"P","excerpts":["a","b"]}]}}}"#;
        assert_eq!(Service::Parallel.read(parallel).unwrap()[0].summary, "a b");

        let firecrawl = r#"{"success":true,"data":{"web":[
            {"url":"https://a.test/f","title":"F","description":"d"},
            {"url":"javascript:alert(1)","title":"no"}]}}"#;
        assert_eq!(Service::Firecrawl.read(firecrawl).unwrap().len(), 1);

        let refused = r#"{"result":{"isError":true,"content":[{"text":"error (401): bad key"}]}}"#;
        assert!(Service::Exa.read(refused).unwrap_err().contains("401"));
    }

    /// Asks the real services. Run by hand when search misbehaves:
    /// `cargo test -p nexus-hub live_services -- --ignored --nocapture`
    #[tokio::test]
    #[ignore = "needs the internet"]
    async fn live_services_answer() {
        let search = Search::default();
        for service in SERVICES {
            match search.ask(service, "rust async book", "").await {
                Ok(hits) => println!("{}: {} results", service.name(), hits.len()),
                Err(error) => println!("{}: {error}", service.name()),
            }
        }
    }

    #[test]
    fn the_result_page_keeps_page_text_as_text() {
        let found = Found {
            source: "Exa",
            note: None,
            hits: vec![Hit {
                title: "<script>x</script>".into(),
                url: "https://a.test/?q=\"><b>".into(),
                summary: "a & b".into(),
            }],
        };
        let html = page("<img src=x>", &found);
        assert!(!html.contains("<script>x"));
        assert!(!html.contains("<img"));
        assert!(!html.contains("\"><b>"));
        assert!(html.contains("a &amp; b"));
    }
}
