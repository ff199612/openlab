//! Optional loopback transport. No model, task or file API: the only payloads
//! are this viewport's rendered pixels and a small subset of egui input.
use egui::{ColorImage, Context, Event, Key, Modifiers, PointerButton, RawInput, Rect};
use serde::Deserialize;
use std::{
    collections::HashMap,
    io::{self, BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, SyncSender},
        Arc, Mutex,
    },
    thread,
    time::Duration,
};

#[derive(Deserialize, Debug)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
enum Input {
    Move {
        x: f32,
        y: f32,
    },
    Button {
        x: f32,
        y: f32,
        down: bool,
        button: u8,
        shift: bool,
        ctrl: bool,
    },
    Wheel {
        x: f32,
        y: f32,
        dx: f32,
        dy: f32,
    },
    Leave,
    Text {
        text: String,
    },
    Key {
        key: String,
        ctrl: bool,
        shift: bool,
    },
}
fn modifiers(ctrl: bool, shift: bool) -> Modifiers {
    Modifiers {
        ctrl,
        command: ctrl,
        shift,
        ..Default::default()
    }
}
impl Input {
    fn apply(self, area: Rect, raw: &mut RawInput) {
        let pos =
            |x: f32, y: f32| area.min + area.size() * egui::vec2(x.clamp(0., 1.), y.clamp(0., 1.));
        match self {
            Self::Move { x, y } => raw.events.push(Event::PointerMoved(pos(x, y))),
            Self::Leave => raw.events.push(Event::PointerGone),
            Self::Button {
                x,
                y,
                button,
                down,
                ctrl,
                shift,
            } => {
                let button = match button {
                    0 => PointerButton::Primary,
                    1 => PointerButton::Middle,
                    2 => PointerButton::Secondary,
                    _ => return,
                };
                let pos = pos(x, y);
                raw.modifiers = modifiers(ctrl, shift);
                raw.events.push(Event::PointerMoved(pos));
                raw.events.push(Event::PointerButton {
                    pos,
                    button,
                    pressed: down,
                    modifiers: raw.modifiers,
                });
            }
            Self::Wheel { x, y, dx, dy } => {
                raw.events.push(Event::PointerMoved(pos(x, y)));
                raw.events.push(Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(-dx.clamp(-2000., 2000.), -dy.clamp(-2000., 2000.)),
                    modifiers: Modifiers::NONE,
                });
            }
            Self::Text { text } => {
                if !text.is_empty() {
                    raw.events.push(Event::Text(text));
                }
            }
            Self::Key { key, ctrl, shift } => {
                let Some(key) = Key::from_name(&key) else {
                    return;
                };
                raw.modifiers = modifiers(ctrl, shift);
                for pressed in [true, false] {
                    raw.events.push(Event::Key {
                        key,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers: raw.modifiers,
                    });
                }
            }
        }
    }
}

#[derive(Default)]
struct Frames {
    wanted: AtomicBool,
    applied: AtomicU64,
    latest: Mutex<(u64, Arc<Vec<u8>>)>,
}
pub struct Mirror {
    input: Receiver<Input>,
    encode: SyncSender<Arc<ColorImage>>,
    frames: Arc<Frames>,
}
impl Mirror {
    pub fn start(socket: TcpListener, ctx: Context) -> io::Result<Self> {
        let host = socket.local_addr()?.to_string();
        let frames = Arc::new(Frames::default());
        let (tx, input) = mpsc::sync_channel(128);
        let (encode, rx) = mpsc::sync_channel::<Arc<ColorImage>>(1);
        let out = frames.clone();
        thread::Builder::new()
            .name("mirror-encode".into())
            .spawn(move || {
                let mut last: Option<Arc<ColorImage>> = None;
                for frame in rx {
                    if last
                        .as_ref()
                        .is_some_and(|v| v.size == frame.size && v.pixels == frame.pixels)
                    {
                        continue;
                    }
                    let [w, h] = frame.size;
                    let mut rgb = Vec::with_capacity(w * h * 3);
                    for p in &frame.pixels {
                        rgb.extend_from_slice(&p.to_array()[..3]);
                    }
                    let mut bytes = Vec::new();
                    if image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 91)
                        .encode(&rgb, w as u32, h as u32, image::ExtendedColorType::Rgb8)
                        .is_ok()
                    {
                        let mut slot = out.latest.lock().unwrap();
                        *slot = (slot.0.wrapping_add(1), Arc::new(bytes));
                        last = Some(frame);
                    }
                }
            })?;
        // Bound both concurrent connections and outstanding UI work.
        let (accept, queue) = mpsc::sync_channel::<TcpStream>(12);
        let queue = Arc::new(Mutex::new(queue));
        for _ in 0..4 {
            let (queue, host, tx, ctx, frames) = (
                queue.clone(),
                host.clone(),
                tx.clone(),
                ctx.clone(),
                frames.clone(),
            );
            thread::Builder::new()
                .name("mirror-http".into())
                .spawn(move || loop {
                    let client = queue.lock().unwrap().recv();
                    let Ok(mut stream) = client else { break };
                    let timeout = Some(Duration::from_secs(3));
                    if stream.set_read_timeout(timeout).is_err()
                        || stream.set_write_timeout(timeout).is_err()
                    {
                        continue;
                    }
                    let _ = serve(&mut stream, &host, &tx, &ctx, &frames);
                })?;
        }
        thread::Builder::new()
            .name("mirror-local".into())
            .spawn(move || {
                for stream in socket.incoming().flatten() {
                    let _ = accept.try_send(stream);
                }
            })?;
        Ok(Self {
            input,
            encode,
            frames,
        })
    }
    pub fn raw(&mut self, ctx: &Context, raw: &mut RawInput) {
        // Readback is done during painting, not via a next-frame screenshot.
        // Browser focus must survive the intervening screenshot frames, even
        // when the Windows foreground application is the browser itself.
        raw.focused = true;
        if let Some(info) = raw.viewports.get_mut(&raw.viewport_id) {
            info.focused = Some(true);
        }
        // Give focus changes, presses and releases separate egui passes.
        if let Ok(input) = self.input.try_recv() {
            raw.modifiers = Modifiers::NONE;
            let area = raw.screen_rect.unwrap_or_else(|| ctx.screen_rect());
            input.apply(area, raw);
            self.frames.applied.fetch_add(1, Ordering::Relaxed);
            self.frames.wanted.store(true, Ordering::Relaxed);
            ctx.request_repaint();
        }
    }
    pub fn tick(&self, ctx: &Context) {
        if !self.frames.wanted.swap(false, Ordering::Relaxed) {
            return;
        }
        let rect = ctx.screen_rect();
        if !rect.is_positive()
            || ctx.input(|i| {
                i.viewport().minimized == Some(true)
                    || i.viewport().inner_rect.is_some_and(|r| !r.is_positive())
            })
        {
            return;
        }
        // eframe drains Screenshot commands on a later frame, which may by
        // then have zero width. Check the actual framebuffer at readback.
        let encode = self.encode.clone();
        let callback = eframe::egui_glow::CallbackFn::new(move |info, painter| {
            if let Some(image) =
                checked_readback(info.screen_size_px, |size| painter.read_screen_rgba(size))
            {
                let _ = encode.try_send(Arc::new(image));
            }
        });
        ctx.debug_painter().add(egui::PaintCallback {
            rect,
            callback: Arc::new(callback),
        });
    }
}

fn checked_readback<T>(size: [u32; 2], read: impl FnOnce([u32; 2]) -> T) -> Option<T> {
    let [w, h] = size;
    if w == 0 || h == 0 || w > 16384 || h > 16384 || w * h > 36_000_000 {
        return None;
    }
    Some(read(size))
}

pub fn listener() -> io::Result<Option<TcpListener>> {
    let Some(port) = std::env::args()
        .skip(1)
        .find_map(|a| a.strip_prefix("--mirror=").map(str::to_owned))
    else {
        return Ok(None);
    };
    let port = port
        .parse::<u16>()
        .ok()
        .filter(|p| *p >= 1024)
        .ok_or(io::ErrorKind::InvalidInput)?;
    let socket = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
    // Never open the ordinary desktop profile when starting a mirror.
    let dir = crate::config::data_dir().join(format!("mirror-{port}"));
    std::fs::create_dir_all(&dir)?;
    std::env::set_var("OPENLAB_DATA_DIR", dir);
    Ok(Some(socket))
}

const HTML: &[u8] = include_bytes!("mirror.html");
fn reply(s: &mut TcpStream, status: &str, mime: &str, version: u64, data: &[u8]) -> io::Result<()> {
    write!(s,"HTTP/1.1 {status}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nCross-Origin-Resource-Policy: same-origin\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'; connect-src 'self'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'\r\nX-Frame: {version}\r\nContent-Type: {mime}\r\n",)?;
    if !status.starts_with("204") {
        write!(s, "Content-Length: {}\r\n", data.len())?;
    }
    s.write_all(b"\r\n")?;
    s.write_all(data)
}
fn allowed(headers: &HashMap<String, String>, host: &str, post: bool) -> bool {
    let header = |k: &str| headers.get(k).map(String::as_str);
    let origin = format!("http://{host}");
    header("host") == Some(host)
        && header("transfer-encoding").is_none()
        && header("origin").is_none_or(|v| v == origin)
        && (!post
            || (header("origin") == Some(origin.as_str())
                && header("x-openlab") == Some("mirror")
                && header("content-type") == Some("application/json")
                && header("sec-fetch-site").is_none_or(|v| v == "same-origin")))
}
fn serve(
    s: &mut TcpStream,
    host: &str,
    tx: &SyncSender<Input>,
    ctx: &Context,
    frames: &Frames,
) -> io::Result<()> {
    let mut reader = BufReader::new(&mut *s);
    let mut head = String::new();
    while head.len() < 16384 {
        if reader
            .by_ref()
            .take((16384 - head.len()) as u64)
            .read_line(&mut head)?
            == 0
        {
            return Ok(());
        }
        if head.ends_with("\r\n\r\n") {
            break;
        }
    }
    let fail = |s: &mut TcpStream| reply(s, "403 Forbidden", "text/plain", 0, b"Rejected");
    if !head.ends_with("\r\n\r\n") {
        return fail(s);
    }
    let mut lines = head.lines();
    let route = lines.next().unwrap_or_default();
    let mut headers = HashMap::new();
    for line in lines.take_while(|l| !l.is_empty()) {
        let Some((key, value)) = line.split_once(':') else {
            return fail(s);
        };
        if headers
            .insert(key.to_ascii_lowercase(), value.trim().to_owned())
            .is_some()
        {
            return fail(s);
        }
    }
    let root = matches!(route, "GET / HTTP/1.1" | "HEAD / HTTP/1.1");
    if !allowed(&headers, host, !root) {
        return fail(s);
    }
    if root {
        return reply(
            s,
            "200 OK",
            "text/html; charset=utf-8",
            0,
            if route.starts_with("GET") { HTML } else { b"" },
        );
    }
    let Some(len) = headers
        .get("content-length")
        .and_then(|s| s.parse::<usize>().ok())
        .filter(|v| *v <= 65536)
    else {
        return fail(s);
    };
    let mut body = vec![0; len];
    reader.read_exact(&mut body)?;
    match route {
        "POST /status HTTP/1.1" => {
            let counters = serde_json::json!({"applied":frames.applied.load(Ordering::Relaxed), "frame":frames.latest.lock().unwrap().0});
            reply(
                s,
                "200 OK",
                "application/json",
                0,
                counters.to_string().as_bytes(),
            )
        }
        "POST /frame HTTP/1.1" => {
            let Ok(version) = serde_json::from_slice::<u64>(&body) else {
                return fail(s);
            };
            if !frames.wanted.swap(true, Ordering::Relaxed) {
                ctx.request_repaint();
            }
            let (n, data) = frames.latest.lock().unwrap().clone();
            if n == 0 || n == version {
                reply(s, "204 No Content", "image/jpeg", n, b"")
            } else {
                reply(s, "200 OK", "image/jpeg", n, &data)
            }
        }
        "POST /input HTTP/1.1" => {
            let Ok(input) = serde_json::from_slice::<Input>(&body) else {
                return fail(s);
            };
            if tx.try_send(input).is_err() {
                return reply(s, "429 Too Many Requests", "text/plain", 0, b"Busy");
            }
            ctx.request_repaint();
            reply(s, "204 No Content", "text/plain", 0, b"")
        }
        _ => fail(s),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_local_same_origin_posts() {
        let host = "127.0.0.1:18741";
        let mut h = HashMap::from([
            ("host".into(), host.into()),
            ("origin".into(), format!("http://{host}")),
            ("x-openlab".into(), "mirror".into()),
            ("content-type".into(), "application/json".into()),
        ]);
        assert!(allowed(&h, host, true));
        assert!(!allowed(&h, "localhost:18741", true));
        h.insert("origin".into(), "null".into());
        assert!(!allowed(&h, host, true));
        h.remove("origin");
        assert!(!allowed(&h, host, true));
    }
    #[test]
    fn no_readback_on_zero_width_or_minimized_and_resume() {
        let ctx = Context::default();
        let (_tx, input) = mpsc::sync_channel(1);
        let (encode, _rx) = mpsc::sync_channel(1);
        let mirror = Mirror {
            input,
            encode,
            frames: Arc::new(Frames::default()),
        };
        for (w, h, minimized) in [
            (0., 800., false),
            (0., 0., true),
            (1280., 0., false),
            (1280., 800., true),
            (1280., 800., false),
        ] {
            let rect = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h));
            let mut raw = RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            };
            let info = raw.viewports.get_mut(&egui::ViewportId::ROOT).unwrap();
            info.inner_rect = Some(rect);
            info.minimized = Some(minimized);
            mirror.frames.wanted.store(true, Ordering::Relaxed);
            let out = ctx.run(raw, |ctx| mirror.tick(ctx));
            let shot = out.viewport_output[&egui::ViewportId::ROOT]
                .commands
                .iter()
                .any(|c| matches!(c, egui::ViewportCommand::Screenshot(_)));
            assert!(!shot, "no delayed reads across frames");
            let callback = out
                .shapes
                .iter()
                .any(|s| matches!(s.shape, egui::Shape::Callback(_)));
            assert_eq!(
                callback,
                w > 0. && h > 0. && !minimized,
                "{w} x {h}, minimized={minimized}"
            );
        }
    }
    #[test]
    fn resize_between_layout_and_glow_readback() {
        for size in [[0, 800], [1280, 0], [0, 0], [u32::MAX, 2], [1920, 1200]] {
            let result = checked_readback(size, |[w, h]| {
                let data = vec![0u8; (w * h * 4) as usize];
                data.chunks_exact((w * 4) as usize).count()
            });
            assert_eq!(
                result,
                if size == [1920, 1200] {
                    Some(1200)
                } else {
                    None
                }
            );
        }
    }
    #[test]
    fn normalized_pointer_and_chinese_text() {
        let mut raw = RawInput::default();
        let area = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280., 800.));
        for s in [
            r#"{"kind":"move","x":0.25,"y":0.75}"#,
            r#"{"kind":"text","text":"核算完成率"}"#,
            r#"{"kind":"key","key":"Enter","ctrl":false,"shift":false}"#,
        ] {
            serde_json::from_str::<Input>(s)
                .unwrap()
                .apply(area, &mut raw);
        }
        assert_eq!(raw.events[0], Event::PointerMoved(egui::pos2(320., 600.)));
        assert_eq!(raw.events[1], Event::Text("核算完成率".into()));
        assert!(matches!(
            raw.events[2],
            Event::Key {
                key: Key::Enter,
                pressed: true,
                ..
            }
        ));
        assert!(matches!(raw.events[3], Event::Key { pressed: false, .. }));
        assert!(serde_json::from_str::<Input>(r#"{"kind":"file","path":"other"}"#).is_err());
    }
}
