//! Per-inspection state. CDP IDs are scoped to this WebView, and reused on redirects.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::Value;
use std::collections::VecDeque;

const REQUESTS: usize = 256;
const LOGS: usize = 512;
const BODY: usize = 32 * 1024;
const HEADERS: usize = 8192;
const MESSAGE: usize = 4096;

#[derive(Default)]
pub struct Data {
    pub requests: VecDeque<Request>,
    pub logs: VecDeque<Log>,
}

pub struct Log {
    pub level: String,
    pub message: String,
}

#[derive(Default)]
pub struct Request {
    pub id: String,
    pub url: String,
    pub method: String,
    pub kind: String,
    pub status: u16,
    pub ms: f64,
    pub bytes: u64,
    pub failed: bool,
    pub payload: String,
    pub finished: bool,
    start: f64,
    sent: String,
    received: String,
    error: String,
    incomplete: bool,
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

fn clip(s: &str, limit: usize) -> String {
    if s.len() <= limit {
        return s.to_owned();
    }
    let mut end = limit;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &s[..end])
}

fn header_lines(headers: &Value) -> (String, bool) {
    let mut lines = String::new();
    if let Some(map) = headers.as_object() {
        for (name, value) in map {
            let value = text(value);
            if lines.len() + name.len() + value.len() + 3 > HEADERS {
                lines.push('…');
                return (lines, true);
            }
            lines.push_str(name);
            lines.push_str(": ");
            lines.push_str(value);
            lines.push('\n');
        }
    }
    (lines, false)
}

impl Request {
    pub fn matches(&self, filter: usize) -> bool {
        match filter {
            1 => matches!(self.kind.as_str(), "Fetch" | "XHR"),
            2 => self.kind == "WebSocket",
            3 => self.failed || self.status >= 400,
            _ => true,
        }
    }

    pub fn headers(&self) -> String {
        format!(
            "{} {}\n{}\nRequest\n{}\nResponse\n{}",
            self.method, self.url, self.error, self.sent, self.received
        )
    }

    /// PowerShell 7 literal arguments. Never emit an option that can load a
    /// local file from page-controlled input, or replay a truncated request.
    pub fn curl(&self) -> String {
        let quote = |s: &str| format!("'{}'", s.replace('\'', "''"));
        if self.incomplete
            || self.method.is_empty()
            || !url::Url::parse(&self.url).is_ok_and(|url| {
                url.has_host() && matches!(url.scheme(), "https" | "http" | "ws" | "wss")
            })
        {
            return String::new();
        }
        let mut command = format!(
            "curl.exe --disable --globoff --compressed --request {} --url {}",
            quote(&self.method),
            quote(&self.url)
        );
        for line in self.sent.lines() {
            let Some((key, _)) = line.split_once(':') else {
                continue;
            };
            if key.is_empty()
                || key.trim_start().starts_with('@')
                || matches!(
                    key.to_ascii_lowercase().as_str(),
                    "host" | "content-length" | "transfer-encoding" | "accept-encoding"
                )
            {
                continue;
            }
            command.push_str(" --header ");
            command.push_str(&quote(line));
        }
        if !self.payload.is_empty() {
            command.push_str(" --data-raw ");
            command.push_str(&quote(&self.payload));
        }
        // PowerShell also recognises typographic quotation marks as delimiters.
        if command.len() > 30_000
            || command.contains(['‘', '’', '‚', '‛'])
            || command
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\t' | '\r' | '\n'))
        {
            return String::new();
        }
        command
    }

    fn response(&mut self, value: &Value) {
        self.status = value["status"].as_f64().unwrap_or_default() as u16;
        self.received = header_lines(&value["headers"]).0;
        self.bytes = value["encodedDataLength"].as_f64().unwrap_or_default() as u64;
    }
}

impl Data {
    fn log(&mut self, level: &str, message: &str) {
        if self.logs.len() == LOGS {
            self.logs.pop_front();
        }
        self.logs.push_back(Log {
            level: match level {
                "error" | "assert" => "error",
                "warning" | "warn" => "warning",
                _ => "log",
            }
            .into(),
            message: clip(message, MESSAGE),
        });
    }

    pub fn event(&mut self, method: &str, value: &Value) {
        match method {
            "Runtime.consoleAPICalled" => {
                let mut message = String::new();
                for arg in value["args"].as_array().into_iter().flatten() {
                    if !message.is_empty() {
                        message.push(' ');
                    }
                    if let Some(value) = arg.get("value") {
                        if let Some(s) = value.as_str() {
                            message.push_str(&clip(s, MESSAGE));
                        } else {
                            message.push_str(&value.to_string());
                        }
                    } else {
                        message.push_str(&clip(text(&arg["description"]), MESSAGE));
                    }
                    if message.len() >= MESSAGE {
                        break;
                    }
                }
                self.log(text(&value["type"]), &message);
            }
            "Runtime.exceptionThrown" => {
                let details = &value["exceptionDetails"];
                self.log(
                    "error",
                    details["exception"]["description"]
                        .as_str()
                        .unwrap_or_else(|| text(&details["text"])),
                );
            }
            "Log.entryAdded" => {
                let entry = &value["entry"];
                self.log(text(&entry["level"]), text(&entry["text"]));
            }
            _ => self.network(method, value),
        }
    }

    fn network(&mut self, method: &str, value: &Value) {
        let id = text(&value["requestId"]);
        if id.is_empty() || id.len() > 256 {
            return;
        }
        let stamp = value["timestamp"].as_f64().unwrap_or_default();
        let previous = self.requests.iter_mut().rev().find(|r| r.id == id);
        if let Some(row) = previous
            && !row.finished
        {
            if value["timestamp"].is_number() {
                row.ms = ((stamp - row.start) * 1000.).max(0.);
            }
            match method {
                "Network.requestWillBeSent" => {
                    row.response(&value["redirectResponse"]);
                    row.finished = true;
                }
                "Network.responseReceived" | "Network.webSocketHandshakeResponseReceived" => {
                    row.response(&value["response"]);
                    if let Some(kind) = value["type"].as_str() {
                        row.kind = clip(kind, 32);
                    }
                }
                "Network.loadingFinished" => {
                    row.bytes = value["encodedDataLength"].as_f64().unwrap_or_default() as u64;
                    row.finished = true;
                }
                "Network.loadingFailed" | "Network.webSocketFrameError" => {
                    row.error = clip(text(&value["errorText"]), 512);
                    row.failed = true;
                    row.finished = true;
                }
                "Network.webSocketWillSendHandshakeRequest" => {
                    row.start = stamp;
                    row.ms = 0.;
                    let (sent, truncated) = header_lines(&value["request"]["headers"]);
                    row.sent = sent;
                    row.incomplete |= truncated;
                }
                "Network.webSocketClosed" => row.finished = true,
                _ => {}
            }
        }
        let socket = method == "Network.webSocketCreated";
        if !socket && method != "Network.requestWillBeSent" {
            return;
        }
        let request = if socket { value } else { &value["request"] };
        let url = text(&request["url"]);
        let payload = text(&request["postData"]);
        let verb = request["method"].as_str().unwrap_or("GET");
        let (sent, truncated) = header_lines(&request["headers"]);
        if self.requests.len() == REQUESTS {
            self.requests.pop_front();
        }
        self.requests.push_back(Request {
            id: id.to_owned(),
            url: clip(url, 8192),
            method: clip(verb, 32),
            kind: if socket {
                "WebSocket".into()
            } else {
                clip(text(&value["type"]), 32)
            },
            start: stamp,
            sent,
            payload: clip(payload, BODY),
            incomplete: truncated
                || url.len() > 8192
                || verb.len() > 32
                || payload.len() > BODY
                || (request["hasPostData"] == true && !request["postData"].is_string()),
            ..Default::default()
        });
    }
}

/// Read only the two public JSON segments. Claims are unverified display data.
pub fn decode_jwt(value: &str) -> Option<String> {
    fn segment(raw: &str) -> Option<Value> {
        let bytes = URL_SAFE_NO_PAD.decode(raw).ok()?;
        serde_json::from_slice(&bytes).ok()
    }
    fn decode(token: &str) -> Option<String> {
        let mut parts = token.split('.');
        let (h, p, _signature) = (parts.next()?, parts.next()?, parts.next()?);
        if parts.next().is_some() {
            return None;
        }
        let header = segment(h)?;
        header["alg"].as_str()?;
        let payload = segment(p)?;
        payload.as_object()?;
        let now = crate::now() as f64;
        let expiry = match payload["exp"].as_f64() {
            Some(exp) if exp <= now => format!("{exp} · Đã hết hạn"),
            Some(exp) => format!("{exp} · Còn {:.0} giây", exp - now),
            None => "Không có".into(),
        };
        Some(format!(
            "JWT · Chưa xác minh chữ ký\nexp (Unix) {expiry}\nHeader\n{header:#}\nPayload\n{payload:#}"
        ))
    }
    if value.len() > 64 * 1024 {
        return None;
    }
    value
        .split(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '.' | '-' | '_'))
        .find_map(decode)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn redirect_starts_a_distinct_request_and_finishes_the_last_hop() {
        let mut data = Data::default();
        data.event(
            "Network.requestWillBeSent",
            &json!({"requestId":"a","timestamp":0,"type":"XHR","request":{
                "method":"GET","url":"https://example.org/a"}}),
        );
        data.event(
            "Network.requestWillBeSent",
            &json!({"requestId":"a","timestamp":0.5,"type":"Fetch",
                "redirectResponse":{"status":302,"encodedDataLength":75},
                "request":{"method":"GET","url":"https://example.org/b"}}),
        );
        data.event(
            "Network.responseReceived",
            &json!({"requestId":"a","response":{"status":404,"headers":{"Vary":"Origin"}}}),
        );
        data.event(
            "Network.loadingFinished",
            &json!({"requestId":"a","timestamp":0.75,"encodedDataLength":432}),
        );
        assert_eq!(data.requests.len(), 2);
        let first = &data.requests[0];
        assert!(first.finished && first.matches(1) && !first.matches(3));
        assert_eq!((first.status, first.ms, first.bytes), (302, 500., 75));
        let last = &data.requests[1];
        assert!(last.finished && last.matches(1) && last.matches(3));
        assert_eq!((last.status, last.ms, last.bytes), (404, 250., 432));
        assert!(last.headers().contains("Vary: Origin"));
    }

    #[test]
    fn websocket_handshake_and_transport_errors() {
        let mut data = Data::default();
        data.event(
            "Network.webSocketCreated",
            &json!({"requestId":"w","url":"wss://example.org/"}),
        );
        data.event(
            "Network.webSocketWillSendHandshakeRequest",
            &json!({"requestId":"w","timestamp":12,"request":{"headers":{"Upgrade":"websocket"}}}),
        );
        data.event(
            "Network.webSocketHandshakeResponseReceived",
            &json!({"requestId":"w","timestamp":12.125,"response":{"status":101}}),
        );
        let socket = &data.requests[0];
        assert!(socket.matches(2) && !socket.matches(3));
        assert!(socket.headers().contains("Upgrade: websocket"));
        assert_eq!((socket.status, socket.ms), (101, 125.));
        data.event(
            "Network.webSocketFrameError",
            &json!({"requestId":"w","errorText":"closed"}),
        );
        assert!(data.requests[0].matches(3));
        assert!(data.requests[0].headers().contains("closed"));
    }

    #[test]
    fn curl_uses_literal_arguments_and_never_replays_truncated_input() {
        let mut data = Data::default();
        let mut event = json!({"requestId":"p","request":{
            "method":"POST","url":"https://example.org/a?b=1&c=2",
            "headers":{"X-Note":"it's a test","@file":"skip","Content-Length":"1"},
            "postData":"@test'$(value)" }});
        data.event("Network.requestWillBeSent", &event);
        let command = data.requests[0].curl();
        assert!(command.contains("--data-raw '@test''$(value)'"));
        assert!(command.contains("--header 'X-Note: it''s a test'"));
        assert!(!command.contains("@file") && !command.contains("Content-Length"));
        event["request"]["postData"] = json!("à".repeat(BODY));
        data.event("Network.requestWillBeSent", &event);
        assert!(data.requests[1].payload.ends_with('…'));
        assert!(data.requests[1].curl().is_empty());
        event["request"]["postData"] = json!("’");
        data.event("Network.requestWillBeSent", &event);
        assert!(data.requests[2].curl().is_empty());
    }

    #[test]
    fn console_and_network_stay_bounded_and_ordered() {
        let mut data = Data::default();
        for i in 0..=LOGS {
            data.event("Log.entryAdded", &json!({"entry":{"text":i.to_string()}}));
        }
        data.event(
            "Runtime.consoleAPICalled",
            &json!({"type":"warning","args":[{"value":"value"},{"value":42},{"description":"Object"}]}),
        );
        data.event(
            "Runtime.exceptionThrown",
            &json!({"exceptionDetails":{"exception":{"description":"Test error"}}}),
        );
        assert_eq!(data.logs.len(), LOGS);
        assert_eq!(data.logs[0].message, "3");
        assert_eq!(data.logs[LOGS - 2].message, "value 42 Object");
        assert_eq!(data.logs[LOGS - 2].level, "warning");
        assert_eq!(data.logs[LOGS - 1].level, "error");
        for i in 0..=REQUESTS {
            data.event(
                "Network.requestWillBeSent",
                &json!({"requestId":i.to_string()}),
            );
        }
        assert_eq!(data.requests.len(), REQUESTS);
        assert_eq!(data.requests[0].id, "1");
    }

    #[test]
    fn jwt_reads_unverified_json_claims_in_nested_storage_or_bearer_strings() {
        let h = URL_SAFE_NO_PAD.encode(br#"{"alg":"none"}"#);
        let p = URL_SAFE_NO_PAD.encode(br#"{"exp":1,"sub":"demo"}"#);
        let token = format!("{h}.{p}.");
        for value in [
            format!("Bearer {token}"),
            json!({"nested":{"token":token}}).to_string(),
        ] {
            let decoded = decode_jwt(&value).unwrap();
            assert!(decoded.contains("none") && decoded.contains("demo"));
            assert!(decoded.contains("Đã hết hạn"));
        }
        for value in ["a.b.c", "{}", "invalid", "a.b.c.d"] {
            assert_eq!(decode_jwt(value), None);
        }
    }
}
