use base64::Engine;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Clone, Debug)]
pub struct ChatJob {
    pub conv_id: String,
    pub msg_id: String,
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub system_prompt: String,
    pub temperature: f32,
    pub history: Vec<ChatMessage>,
    pub context_tokens: usize,
    pub cancel: Arc<AtomicBool>,
}

#[derive(Debug)]
pub enum BgEvent {
    ChatDelta {
        conv_id: String,
        msg_id: String,
        reasoning: bool,
        text: String,
    },
    ChatDone {
        conv_id: String,
        msg_id: String,
        stopped: bool,
    },
    ChatError {
        conv_id: String,
        msg_id: String,
        message: String,
    },
    TaskUpdate {
        conv_id: String,
        msg_id: String,
        state: Option<crate::harness::State>,
        ack: Option<Sender<bool>>,
        token: Arc<AtomicBool>,
        error: Option<String>,
    },
    ModelsFetched {
        result: Result<Vec<String>, String>,
    },
    ImageDone {
        id: String,
        prompt: String,
        model: String,
        size: String,
        result: Result<Vec<u8>, String>,
    },
}

pub(crate) fn intranet() -> bool {
    std::env::var("OPENLAB_INTRANET_ONLY").as_deref() == Ok("1")
}

pub(crate) fn validate_url(raw: &str, local: bool) -> Result<(), String> {
    let u = url::Url::parse(raw).map_err(|_| "模型地址无效")?;
    if !matches!(u.scheme(), "https" | "http") || !u.username().is_empty() || u.password().is_some()
        || u.query().is_some() || u.fragment().is_some() || u.host().is_none() {
        return Err("请使用不含凭据、查询串或片段的 HTTP(S) 服务地址".into());
    }
    if local && !match u.host() {
        Some(url::Host::Ipv4(ip)) => ip.is_loopback() || ip.is_private(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback() || ip.is_unique_local(),
        _ => false,
    } { return Err("内网模式仅允许回环或私有 IP，请使用明确的 IP 地址。".into()); }
    Ok(())
}

pub(crate) fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .redirects(0)
        .try_proxy_from_env(false)
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(600))
        .timeout_write(Duration::from_secs(30))
        .build()
}

fn endpoint(base_url: &str, path: &str) -> String {
    let base = crate::config::normalize_base_url(base_url);
    format!("{base}{path}")
}

pub(crate) fn auth_request(req: ureq::Request, api_key: &str) -> ureq::Request {
    if api_key.trim().is_empty() {
        req
    } else {
        req.set("Authorization", &format!("Bearer {}", api_key.trim()))
    }
}

fn error_from_response(resp: ureq::Response) -> String {
    let status = resp.status();
    let mut body = String::new();
    let _ = resp.into_reader().take(32 * 1024).read_to_string(&mut body);
    if let Ok(v) = serde_json::from_str::<Value>(&body) {
        if let Some(msg) = v
            .pointer("/error/message")
            .and_then(Value::as_str)
            .or_else(|| v.get("message").and_then(Value::as_str))
        {
            return friendly_status(status, Some(msg));
        }
    }
    let trimmed = body.trim();
    let detail = if trimmed.is_empty() {
        String::new()
    } else {
        format!("：{}", trimmed.chars().take(240).collect::<String>())
    };
    friendly_status(status, Some(&detail))
}

fn friendly_status(status: u16, detail: Option<&str>) -> String {
    let hint = match status {
        401 => "认证失败，请检查 API Key",
        403 => "没有访问权限，请检查 API Key 或模型权限",
        404 => "接口不存在，请检查 Base URL 是否以 /v1 结尾",
        408 | 504 => "模型服务超时，请稍后重试",
        429 => "请求过于频繁或额度不足，请稍后重试",
        500..=599 => "模型服务内部错误，请稍后重试",
        _ => "",
    };
    let d = detail.unwrap_or("").trim();
    match (hint.is_empty(), d.is_empty()) {
        (false, true) => format!("{hint}（HTTP {status}）"),
        (false, false) => format!("{hint}（HTTP {status}）{d}"),
        (true, true) => format!("请求失败（HTTP {status}）"),
        (true, false) => format!("请求失败（HTTP {status}）{d}"),
    }
}

fn friendly_ureq_error(err: ureq::Error, url: &str) -> String {
    match err {
        ureq::Error::Status(_, resp) => error_from_response(resp),
        ureq::Error::Transport(t) => {
            let msg = t.to_string();
            let lower = msg.to_lowercase();
            if lower.contains("certificate") || lower.contains("tls") || lower.contains("ssl") {
                format!("TLS 连接失败：{msg}。内网自签证书建议改用受信任证书，或使用内网 HTTP 地址。")
            } else if lower.contains("timed out") || lower.contains("timeout") {
                format!("连接超时：{url}。请确认地址可达、防火墙已放行。")
            } else if lower.contains("refused") || lower.contains("failed to connect") {
                format!("无法连接模型服务：{url}。请确认服务已启动、端口正确且处于同一内网。")
            } else {
                format!("无法连接模型服务：{url}（{msg}）")
            }
        }
    }
}

pub(crate) fn content_to_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(items) => {
            let mut out = String::new();
            for item in items {
                if let Some(s) = item
                    .get("text")
                    .and_then(Value::as_str)
                    .or_else(|| item.get("content").and_then(Value::as_str))
                {
                    out.push_str(s);
                }
            }
            out
        }
        _ => String::new(),
    }
}

fn parse_delta(value: &Value) -> Result<(String, String), String> {
    if let Some(err) = value.get("error") {
        let msg = err
            .get("message")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| err.to_string());
        return Err(msg);
    }
    let delta = value
        .pointer("/choices/0/delta")
        .or_else(|| value.pointer("/choices/0/message"));
    let Some(delta) = delta else {
        return Ok((String::new(), String::new()));
    };
    let content = delta
        .get("content")
        .map(content_to_string)
        .unwrap_or_default();
    let reasoning = delta
        .get("reasoning_content")
        .or_else(|| delta.get("reasoning"))
        .map(content_to_string)
        .unwrap_or_default();
    Ok((content, reasoning))
}

fn build_payload(job: &ChatJob, stream: bool) -> Value {
    let mut messages: Vec<Value> = Vec::new();
    let system = job.system_prompt.trim();
    if !system.is_empty() {
        messages.push(json!({"role": "system", "content": system}));
    }
    // Keep the newest messages inside a conservative byte budget derived from
    // the user-selected context tier. Chinese text is roughly 1 token per 3 bytes;
    // English is closer to 4 bytes per token, so 2 bytes per token is safe.
    let budget = job.context_tokens.saturating_mul(2).max(64 * 1024);
    let mut chosen: Vec<Value> = Vec::new();
    let mut used = 0usize;
    for m in job.history.iter().rev() {
        let len = m.content.len() + 16;
        if !chosen.is_empty() && used + len > budget {
            break;
        }
        used += len;
        chosen.push(json!({"role": m.role, "content": m.content}));
    }
    chosen.reverse();
    messages.extend(chosen);
    let mut payload = json!({
        "model": job.model,
        "messages": messages,
        "stream": stream,
        "temperature": job.temperature,
    });
    if stream {
        payload["stream_options"] = json!({"include_usage": true});
    }
    payload
}

pub fn spawn_chat(
    ctx: egui::Context,
    tx: Sender<BgEvent>,
    job: ChatJob,
) {
    thread::spawn(move || {
        run_chat(ctx, tx, job);
    });
}

fn run_chat(ctx: egui::Context, tx: Sender<BgEvent>, job: ChatJob) {
    if let Err(message) = validate_url(&job.base_url, intranet()) {
        let _ = tx.send(BgEvent::ChatError { conv_id: job.conv_id, msg_id: job.msg_id, message });
        ctx.request_repaint();
        return;
    }
    let url = endpoint(&job.base_url, "/chat/completions");
    let payload = build_payload(&job, true);
    let req = agent()
        .post(&url)
        .set("Content-Type", "application/json")
        .set("Accept", "text/event-stream, application/json");
    let req = auth_request(req, &job.api_key);
    let resp = match req.send_json(payload) {
        Ok(r) => r,
        Err(e) => {
            let message = friendly_ureq_error(e, &url);
            let _ = tx.send(BgEvent::ChatError {
                conv_id: job.conv_id.clone(),
                msg_id: job.msg_id.clone(),
                message,
            });
            ctx.request_repaint();
            return;
        }
    };

    if (300..400).contains(&resp.status()) {
        let _ = tx.send(BgEvent::ChatError { conv_id: job.conv_id, msg_id: job.msg_id, message: "拒绝跟随模型服务重定向".into() });
        ctx.request_repaint();
        return;
    }
    let content_type = resp
        .header("content-type")
        .unwrap_or_default()
        .to_lowercase();
    let is_sse = content_type.contains("text/event-stream");

    let mut has_answer = false;
    let mut emit = |value: &Value| -> Result<(), String> {
        let (content, reasoning) = parse_delta(value).map_err(|e| format!("模型返回错误：{e}"))?;
        has_answer |= !content.trim().is_empty();
        for (reasoning, text) in [(true, reasoning), (false, content)] {
            if !text.is_empty() {
                let _ = tx.send(BgEvent::ChatDelta {
                    conv_id: job.conv_id.clone(),
                    msg_id: job.msg_id.clone(),
                    reasoning,
                    text,
                });
                ctx.request_repaint();
            }
        }
        Ok(())
    };
    let result = read_chat(resp, is_sse, &job.cancel, &mut emit);
    let stopped = job.cancel.load(Ordering::Relaxed);
    let event = match result {
        Err(message) if !stopped => BgEvent::ChatError {
            conv_id: job.conv_id, msg_id: job.msg_id, message,
        },
        _ if !stopped && !has_answer => BgEvent::ChatError {
            conv_id: job.conv_id,
            msg_id: job.msg_id,
            message: "模型未返回正文。请确认模型名称、输出长度及 Chat Completions 支持。".into(),
        },
        _ => BgEvent::ChatDone { conv_id: job.conv_id, msg_id: job.msg_id, stopped },
    };
    let _ = tx.send(event);
    ctx.request_repaint();
}

fn read_chat(
    resp: ureq::Response,
    is_sse: bool,
    cancel: &AtomicBool,
    mut emit: impl FnMut(&Value) -> Result<(), String>,
) -> Result<(), String> {
    let mut reader = BufReader::new(resp.into_reader());
    let mut line = String::new();
    let mut streaming = is_sse;
    let mut finished = false;
    let read_error = |e| format!("读取模型响应失败：{e}");
    while !cancel.load(Ordering::Relaxed) {
        line.clear();
        if reader.read_line(&mut line).map_err(read_error)? == 0 {
            if streaming && !finished {
                return Err("模型响应流提前中断，未收到结束标记，回答可能不完整。".into());
            }
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Some gateways return SSE with a generic or JSON content type.
        if !streaming {
            streaming = trimmed.starts_with("data:") || trimmed.starts_with(':')
                || trimmed.starts_with("event:") || trimmed.starts_with("id:") || trimmed.starts_with("retry:");
            if !streaming {
                reader.read_to_string(&mut line).map_err(read_error)?;
                let value = serde_json::from_str(&line).map_err(|e| format!("模型响应无法解析：{e}"))?;
                return emit(&value);
            }
        }
        let Some(data) = trimmed.strip_prefix("data:").map(str::trim) else { continue };
        if data == "[DONE]" { break; }
        if data.is_empty() { continue; }
        let value: Value = serde_json::from_str(data).map_err(|e| format!("模型响应流数据损坏：{e}"))?;
        finished |= value.pointer("/choices/0/finish_reason").and_then(Value::as_str)
            .is_some_and(|reason| !reason.is_empty());
        emit(&value)?;
    }
    Ok(())
}

pub fn fetch_models(base_url: &str, api_key: &str) -> Result<Vec<String>, String> {
    validate_url(base_url, intranet())?;
    let url = endpoint(base_url, "/models");
    let req = agent()
        .get(&url)
        .set("Accept", "application/json");
    let req = auth_request(req, api_key);
    let resp = match req.call() {
        Ok(r) if (300..400).contains(&r.status()) => return Err("拒绝跟随服务重定向".into()),
        Ok(r) => r,
        Err(e) => return Err(friendly_ureq_error(e, &url)),
    };
    let mut body = String::new();
    resp.into_reader()
        .take(2 * 1024 * 1024)
        .read_to_string(&mut body)
        .map_err(|e| format!("读取模型列表失败：{e}"))?;
    let value: Value = serde_json::from_str(&body)
        .map_err(|_| format!("服务返回的不是 JSON：{}", body.chars().take(160).collect::<String>()))?;
    let mut models: Vec<String> = Vec::new();
    if let Some(items) = value.get("data").and_then(Value::as_array) {
        for item in items {
            if let Some(id) = item.get("id").and_then(Value::as_str) {
                if !models.iter().any(|m| m == id) {
                    models.push(id.to_string());
                }
            }
        }
    } else if let Some(items) = value.get("models").and_then(Value::as_array) {
        for item in items {
            if let Some(id) = item
                .get("name")
                .or_else(|| item.get("id"))
                .and_then(Value::as_str)
            {
                if !models.iter().any(|m| m == id) {
                    models.push(id.to_string());
                }
            }
        }
    }
    if models.is_empty() {
        return Err("服务有响应，但没有返回模型列表。可直接手动填写模型名称。".into());
    }
    models.sort();
    Ok(models)
}

pub fn spawn_fetch_models(
    ctx: egui::Context,
    tx: Sender<BgEvent>,
    base_url: String,
    api_key: String,
) {
    thread::spawn(move || {
        let result = fetch_models(&base_url, &api_key);
        let _ = tx.send(BgEvent::ModelsFetched { result });
        ctx.request_repaint();
    });
}

pub fn spawn_generate_image(
    ctx: egui::Context,
    tx: Sender<BgEvent>,
    id: String,
    base_url: String,
    api_key: String,
    model: String,
    prompt: String,
    size: String,
) {
    thread::spawn(move || {
        let result = generate_image(&base_url, &api_key, &model, &prompt, &size);
        let _ = tx.send(BgEvent::ImageDone {
            id,
            prompt,
            model,
            size,
            result,
        });
        ctx.request_repaint();
    });
}

fn generate_image(
    base_url: &str,
    api_key: &str,
    model: &str,
    prompt: &str,
    size: &str,
) -> Result<Vec<u8>, String> {
    validate_url(base_url, intranet())?;
    let url = endpoint(base_url, "/images/generations");
    let payload = json!({
        "model": model,
        "prompt": prompt,
        "n": 1,
        "size": size,
        "response_format": "b64_json"
    });
    let req = agent()
        .post(&url)
        .set("Content-Type", "application/json")
        .set("Accept", "application/json");
    let req = auth_request(req, api_key);
    let resp = match req.send_json(payload) {
        Ok(r) if (300..400).contains(&r.status()) => return Err("拒绝跟随服务重定向".into()),
        Ok(r) => r,
        Err(e) => return Err(friendly_ureq_error(e, &url)),
    };
    let mut body = String::new();
    resp.into_reader()
        .take(64 * 1024 * 1024)
        .read_to_string(&mut body)
        .map_err(|e| format!("读取图像响应失败：{e}"))?;
    let value: Value = serde_json::from_str(&body)
        .map_err(|_| format!("图像接口返回的不是 JSON：{}", body.chars().take(160).collect::<String>()))?;
    if let Some(err) = value.get("error") {
        let msg = err
            .get("message")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| err.to_string());
        return Err(format!("图像生成失败：{msg}"));
    }
    let item = value
        .pointer("/data/0")
        .ok_or_else(|| "图像接口未返回图片数据。请确认该服务支持 /images/generations。".to_string())?;
    if let Some(b64) = item.get("b64_json").and_then(Value::as_str) {
        let cleaned = b64.strip_prefix("data:").map(|s| {
            s.split_once(',').map(|(_, d)| d).unwrap_or(s)
        }).unwrap_or(b64);
        return base64::engine::general_purpose::STANDARD
            .decode(cleaned.trim())
            .map_err(|e| format!("图片 base64 解码失败：{e}"));
    }
    if let Some(url_val) = item.get("url").and_then(Value::as_str) {
        if let Some(rest) = url_val.strip_prefix("data:") {
            if let Some((_, b64)) = rest.split_once(',') {
                return base64::engine::general_purpose::STANDARD
                    .decode(b64.trim())
                    .map_err(|e| format!("图片 data URL 解码失败：{e}"));
            }
        }
        if intranet() { return Err("内网模式禁止下载模型返回的图片链接，请使用 b64_json。".into()); }
        let resp = agent()
            .get(url_val)
            .call()
            .map_err(|e| friendly_ureq_error(e, url_val))?;
        let mut bytes = Vec::new();
        resp.into_reader()
            .take(64 * 1024 * 1024)
            .read_to_end(&mut bytes)
            .map_err(|e| format!("下载生成图片失败：{e}"))?;
        if bytes.is_empty() {
            return Err("图像接口返回了空图片。".into());
        }
        return Ok(bytes);
    }
    Err("图像接口返回中没有 b64_json 或 url。".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;
    use std::sync::mpsc;
    use std::time::Instant;

    fn one_shot_http(content_type: &str, body: String) -> String {
        mock_http("200 OK", content_type, body)
    }

    fn mock_http(status: &'static str, content_type: &str, body: String) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let ct = content_type.to_string();
        thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 8192];
                let mut request = Vec::new();
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                loop {
                    match stream.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            request.extend_from_slice(&buf[..n]);
                            if let Some(pos) = request
                                .windows(4)
                                .position(|w| w == b"\r\n\r\n")
                            {
                                let head = String::from_utf8_lossy(&request[..pos]);
                                let content_len = head
                                    .lines()
                                    .find_map(|l| {
                                        let l = l.to_ascii_lowercase();
                                        l.strip_prefix("content-length:")
                                            .and_then(|v| v.trim().parse::<usize>().ok())
                                    })
                                    .unwrap_or(0);
                                if request.len() >= pos + 4 + content_len {
                                    break;
                                }
                            }
                        }
                        Err(_) => break,
                    }
                }
                let resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {ct}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.as_bytes().len()
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
                thread::sleep(Duration::from_millis(30));
            }
        });
        format!("http://{addr}/v1")
    }

    #[test]
    fn fetch_models_parses_openai_shape() {
        let base = one_shot_http(
            "application/json",
            r#"{"object":"list","data":[{"id":"qwen2.5:7b"},{"id":"deepseek-chat"},{"id":"qwen2.5:7b"}]}"#
                .into(),
        );
        let models = fetch_models(&base, "").expect("models should parse");
        assert_eq!(models, vec!["deepseek-chat".to_string(), "qwen2.5:7b".to_string()]);
    }

    #[test]
    fn chat_streams_content_and_reasoning() {
        let sse = concat!(
            "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"先分析\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"你好\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"，世界\"}}]}\n\n",
            "data: [DONE]\n\n"
        );
        let (content, reasoning) = mock_chat("200 OK", "text/event-stream", sse).unwrap();
        assert_eq!(reasoning, "先分析");
        assert_eq!(content, "你好，世界");
    }

    #[test]
    fn chat_handles_non_streaming_json() {
        let body = r#"{
            "choices":[{"message":{"content":[{"text":"中文"},{"text":"🌱"}]}}]
        }"#;
        assert_eq!(mock_chat("200 OK", "application/json", body).unwrap().0, "中文🌱");
        for empty in ["", "{}", "{", r#"{"choices":[{"message":{"content":"  "}}]}"#] {
            assert!(mock_chat("200 OK", "application/json", empty).is_err());
        }
    }

    #[test]
    fn chat_reports_http_errors_and_empty_replies() {
        let err = mock_chat("429 Too Many Requests", "application/json", r#"{"error":{"message":"请稍候"}}"#).unwrap_err();
        assert!(err.contains("429") && err.contains("请稍候"));
        for body in ["data: [DONE]\n\n", "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"思考\"}}]}\n\ndata: [DONE]\n\n"] {
            assert!(mock_chat("200 OK", "text/event-stream", body).is_err());
        }
    }

    const PARTIAL: &str = "data: {\"choices\":[{\"delta\":{\"content\":\"中文🌱\"}}]}\r\n\r\n";

    #[test]
    fn chat_rejects_truncated_or_malformed_sse() {
        for ct in ["text/event-stream", "text/plain"] {
            assert!(mock_chat("200 OK", ct, PARTIAL).is_err());
            assert!(mock_chat("200 OK", ct, &format!("{PARTIAL}data: {{\n\ndata: [DONE]\n\n")).is_err());
            let complete = format!("{PARTIAL}data: {{\"choices\":[{{\"finish_reason\":\"stop\"}}]}}\n\n");
            assert_eq!(mock_chat("200 OK", ct, &complete).unwrap().0, "中文🌱");
        }
    }

    #[test]
    fn chat_reports_embedded_error_even_with_wrong_header() {
        let body = format!("{PARTIAL}data: {{\"error\":{{\"message\":\"服务繁忙\"}}}}\n\ndata: [DONE]\n\n");
        for ct in ["text/event-stream", "application/json"] {
            assert!(mock_chat("200 OK", ct, &body).unwrap_err().contains("服务繁忙"));
        }
    }

    fn mock_chat(status: &'static str, ct: &str, body: &str) -> Result<(String, String), String> {
        let base = mock_http(status, ct, body.into());
        let (tx, rx) = mpsc::channel();
        let ctx = egui::Context::default();
        spawn_chat(
            ctx,
            tx,
            ChatJob {
                conv_id: "c1".into(),
                msg_id: "m1".into(),
                base_url: base,
                api_key: "test-key".into(),
                model: "qwen2.5:7b".into(),
                system_prompt: "you are helpful".into(),
                temperature: 0.7,
                history: vec![ChatMessage {
                    role: "user".into(),
                    content: "hello".into(),
                }],
                context_tokens: 256_000,
                cancel: Arc::new(AtomicBool::new(false)),
            },
        );
        let mut content = String::new();
        let mut reasoning = String::new();
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            let ev = rx.recv_timeout(remaining).expect("server should answer");
            match ev {
                BgEvent::ChatDelta { reasoning: r, text, .. } => {
                    if r {
                        reasoning.push_str(&text);
                    } else {
                        content.push_str(&text);
                    }
                }
                BgEvent::ChatDone { stopped, .. } => {
                    assert!(!stopped);
                    break;
                }
                BgEvent::ChatError { message, .. } => return Err(message),
                _ => {}
            }
        }
        Ok((content, reasoning))
    }

    #[test]
    fn image_generation_decodes_b64_png() {
        // 1x1 transparent PNG
        let png_b64 = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";
        let base = one_shot_http(
            "application/json",
            format!(r#"{{"data":[{{"b64_json":"{png_b64}"}}]}}"#),
        );
        let bytes = generate_image(&base, "", "dall-e-3", "a tiny dot", "512x512")
            .expect("image should decode");
        assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G']));
    }
}
