use crate::config::{
    self, context_ids, context_label, effort_ids, effort_label, mode_description, mode_ids,
    mode_label, ThemeMode, APP_NAME,
};
use crate::icons::{self, Icon};
use crate::llm::{
    self, BgEvent, ChatJob, ChatMessage,
};
use crate::markdown;
use crate::pages;
use crate::storage::{
    format_relative, now_secs, Attachment, Conversation, ImageRecord, Message, Store,
};
use crate::theme::{self, Palette};
use crate::ui::{self, fit_text, measure_text};
use chrono::Timelike;
use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, Frame, Layout, Margin, Pos2, Rect,
    RichText, ScrollArea, Sense, Stroke, StrokeKind, TextureHandle, Ui, UiBuilder, Vec2,
};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub enum Page {
    Home,
    Chat(String),
    Images,
    Hosts,
    Skills,
    Team,
    Lab,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskFilter {
    All,
    Mine,
    Attention,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTab {
    Models,
    Appearance,
    Data,
    About,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StarterKind {
    Research,
    Guides,
    Handoff,
}

pub struct StreamState {
    pub conv_id: String,
    pub msg_id: String,
    pub cancel: Arc<AtomicBool>,
}

#[derive(Clone, Debug)]
pub enum TestState {
    Testing,
    Ok(String),
    Err(String),
}

struct ConvRow {
    id: String,
    title: String,
    updated_at: i64,
    attention: bool,
}

pub struct OpenLabApp {
    pub(crate) config: config::Config,
    pub(crate) store: Store,
    pub(crate) page: Page,
    pub(crate) settings_open: bool,
    pub(crate) settings_tab: SettingsTab,
    pub(crate) settings_draft: config::Config,
    pub(crate) settings_models_text: String,
    pub(crate) settings_test: Option<TestState>,
    pub(crate) settings_show_key: bool,
    pub(crate) pending_fetch_models: bool,
    pub(crate) starter_open: Option<StarterKind>,
    pub(crate) task_filter: TaskFilter,
    pub(crate) search: String,
    pub(crate) composer: String,
    document: Option<(String, String)>,
    pub(crate) attachments: Vec<Attachment>,
    pub(crate) focus_composer: bool,
    pub(crate) model_menu_open: bool,
    pub(crate) model_menu_frame: u64,
    pub(crate) model_menu_pos: Pos2,
    pub(crate) model_chip_rect: Rect,
    pub(crate) model_search: String,
    pub(crate) streaming: Option<StreamState>,
    pub(crate) tx: Sender<BgEvent>,
    pub(crate) rx: Receiver<BgEvent>,
    pub(crate) last_theme: Option<ThemeMode>,
    pub(crate) images: Vec<ImageRecord>,
    pub(crate) textures: HashMap<String, TextureHandle>,
    pub(crate) image_prompt: String,
    pub(crate) image_model_input: String,
    pub(crate) image_size: String,
    pub(crate) image_generating: bool,
    pub(crate) image_error: Option<String>,
    pub(crate) image_status: Option<String>,
    pub(crate) toast: Option<(String, f64, bool)>,
    pub(crate) confirm_delete: Option<String>,
    pub(crate) confirm_clear: bool,
    drafts: HashMap<String, (String, Vec<Attachment>)>,
    pub(crate) info_panel_open: bool,
    pub(crate) expanded_reasoning: HashSet<String>,
    pub(crate) ctx: egui::Context,
    pub(crate) screenshot_path: Option<PathBuf>,
    pub(crate) frame_count: u64,
    pub(crate) shot_requested: bool,
    pub(crate) shot_saved: bool,
    pub(crate) mirror: Option<crate::mirror::Mirror>,
    pub(crate) sidebar_open: bool,
    pub(crate) sidebar_width: f32,
    pub(crate) sidebar_dragging: bool,
}

impl OpenLabApp {
    pub fn new(cc: &eframe::CreationContext<'_>, screenshot_path: Option<PathBuf>) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        let config = config::Config::load();
        let theme_now = config.theme;
        theme::apply_theme(&cc.egui_ctx, theme_now);
        let store = Store::load();
        Self::from_parts(cc.egui_ctx.clone(), config, store, screenshot_path)
    }

    fn from_parts(ctx: egui::Context, config: config::Config, store: Store, screenshot_path: Option<PathBuf>) -> Self {
        let theme_now = config.theme;
        let images = store.images.clone();
        let image_prompt = String::new();
        let image_model_input = config.image_model.clone();
        let image_size = config.image_size.clone();
        let sidebar_open = config.sidebar_open;
        let sidebar_width = config.sidebar_width;
        let settings_draft = config.clone();
        let settings_models_text = config.models.join("\n");
        let (tx, rx) = mpsc::channel();
        Self {
            config,
            store,
            page: Page::Home,
            document: None,
            settings_open: false,
            settings_tab: SettingsTab::Models,
            settings_draft,
            settings_models_text,
            settings_test: None,
            settings_show_key: false,
            pending_fetch_models: false,
            starter_open: None,
            task_filter: TaskFilter::All,
            search: String::new(),
            composer: String::new(),
            attachments: Vec::new(),
            focus_composer: false,
            model_menu_open: false,
            model_menu_frame: 0,
            model_menu_pos: Pos2::ZERO,
            model_chip_rect: Rect::NOTHING,
            model_search: String::new(),
            streaming: None,
            tx,
            rx,
            last_theme: Some(theme_now),
            images,
            textures: HashMap::new(),
            image_prompt,
            image_model_input,
            image_size,
            image_generating: false,
            image_error: None,
            image_status: None,
            toast: None,
            confirm_delete: None,
            confirm_clear: false,
            drafts: HashMap::new(),
            info_panel_open: false,
            expanded_reasoning: HashSet::new(),
            ctx,
            screenshot_path,
            frame_count: 0,
            shot_requested: false,
            shot_saved: false,
            mirror: None,
            sidebar_open,
            sidebar_width,
            sidebar_dragging: false,
        }
    }

    pub(crate) fn toast(&mut self, text: impl Into<String>, error: bool) {
        let t = self.ctx.input(|i| i.time);
        self.toast = Some((text.into(), t + 3.2, error));
    }

    pub(crate) fn current_conv_id(&self) -> Option<&str> {
        match &self.page {
            Page::Chat(id) => Some(id.as_str()),
            _ => None,
        }
    }

    fn save_current_draft(&mut self) {
        let key = match &self.page {
            Page::Home => Some("new".to_string()),
            Page::Chat(id) => Some(id.clone()),
            _ => None,
        };
        if let Some(key) = key {
            if self.composer.is_empty() && self.attachments.is_empty() {
                self.drafts.remove(&key);
            } else {
                self.drafts.insert(key, (std::mem::take(&mut self.composer), std::mem::take(&mut self.attachments)));
            }
        }
    }

    fn load_draft_for(&mut self, page: &Page) {
        let key = match page {
            Page::Home => "new",
            Page::Chat(id) => id.as_str(),
            _ => "",
        };
        (self.composer, self.attachments) = self.drafts.remove(key).unwrap_or_default();
    }

    pub(crate) fn navigate(&mut self, page: Page) {
        if self.page == page {
            return;
        }
        self.save_current_draft();
        let is_editor = matches!(self.page, Page::Home | Page::Chat(_));
        let target_editor = matches!(page, Page::Home | Page::Chat(_));
        self.page = page;
        if target_editor {
            let current = self.page.clone();
            self.load_draft_for(&current);
        } else if is_editor {
            self.attachments.clear();
        }
        self.starter_open = None;
        self.model_menu_open = false;
    }

    pub(crate) fn open_settings(&mut self, tab: SettingsTab) {
        self.settings_draft = self.config.clone();
        self.settings_models_text = self.config.models.join("\n");
        self.settings_test = None;
        self.settings_show_key = false;
        self.pending_fetch_models = false;
        self.settings_tab = tab;
        self.settings_open = true;
    }

    pub(crate) fn open_conversation(&mut self, id: String) {
        if self.store.conversation(&id).is_none() {
            return;
        }
        self.navigate(Page::Chat(id));
        self.info_panel_open = false;
    }

    pub(crate) fn new_task(&mut self) {
        self.navigate(Page::Home);
        self.focus_composer = true;
    }

    pub(crate) fn apply_settings_draft(&mut self) {
        let mut draft = self.settings_draft.clone();
        draft.base_url = config::normalize_base_url(&draft.base_url);
        let models = config::parse_models_input(&self.settings_models_text);
        draft.models = if models.is_empty() {
            let dm = draft.default_model.trim().to_string();
            if dm.is_empty() {
                Vec::new()
            } else {
                vec![dm]
            }
        } else {
            models
        };
        if draft.default_model.trim().is_empty() {
            draft.default_model = draft.models.first().cloned().unwrap_or_default();
        }
        if !draft.models.iter().any(|m| m == &draft.default_model) && !draft.default_model.is_empty() {
            draft.models.insert(0, draft.default_model.clone());
        }
        draft.temperature = draft.temperature.clamp(0.0, 2.0);
        self.config = draft;
        self.config.save();
        self.image_model_input = self.config.image_model.clone();
        self.image_size = self.config.image_size.clone();
        self.settings_open = false;
        self.toast("设置已保存", false);
    }

    pub(crate) fn add_file_attachment(&mut self, path: &Path) {
        if self.attachments.len() >= 8 {
            self.toast("最多添加 8 个附件", true);
            return;
        }
        let name = path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "文件".into());
        let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        let content = match crate::documents::read(path) {
            Ok(text) if !text.trim().is_empty() => Some(text),
            Ok(_) => return self.toast("未找到文字，请检查文件是否为空或只有图片", true),
            Err(e) => return self.toast(e, true),
        };
        if self.attachments.iter().any(|a| a.name == name) {
            self.toast("这个文件已经在附件里了", false);
            return;
        }
        self.toast(format!("附件已读取。发送时正文交给 {} · {}", self.config.model(), self.config.base_url), false);
        self.attachments.push(Attachment {
            name,
            content,
            size,
            source: Some(path.to_owned()),
        });
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if dropped.is_empty() {
            return;
        }
        if !matches!(self.page, Page::Home | Page::Chat(_)) {
            return;
        }
        for f in dropped {
            if let Some(path) = f.path {
                self.add_file_attachment(&path);
            }
        }
    }

    fn poll_events(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.rx.try_recv() {
            // A cancelled worker can finish after a different request has started.
            if let BgEvent::ChatDelta { conv_id, msg_id, .. }
                | BgEvent::ChatDone { conv_id, msg_id, .. }
                | BgEvent::ChatError { conv_id, msg_id, .. } = &event
            {
                if !self.streaming.as_ref().is_some_and(|s| &s.conv_id == conv_id && &s.msg_id == msg_id) {
                    continue;
                }
            }
            match event {
                BgEvent::ChatDelta {
                    conv_id,
                    msg_id,
                    reasoning,
                    text,
                } => {
                    if let Some(conv) = self.store.conversation_mut(&conv_id) {
                        if let Some(msg) = conv.messages.iter_mut().find(|m| m.id == msg_id) {
                            if reasoning {
                                msg.reasoning.get_or_insert_with(String::new).push_str(&text);
                            } else {
                                msg.content.push_str(&text);
                            }
                        }
                    }
                }
                BgEvent::ChatDone {
                    conv_id,
                    msg_id,
                    stopped,
                } => {
                    self.streaming = None;
                    if let Some(conv) = self.store.conversation_mut(&conv_id) {
                        if let Some(msg) = conv.messages.iter_mut().find(|m| m.id == msg_id) {
                            if msg.content.trim().is_empty()
                                && msg.reasoning.as_deref().unwrap_or("").trim().is_empty()
                            {
                                if stopped {
                                    msg.content = "（已停止生成）".into();
                                } else {
                                    msg.error =
                                        Some("模型返回了空内容，请检查模型名称或稍后重试。".into());
                                }
                            } else if stopped {
                                msg.content.push_str("\n\n*（已停止生成）*");
                            }
                        }
                    }
                    self.store.touch(&conv_id);
                    self.store.save_conversations();
                }
                BgEvent::ChatError {
                    conv_id,
                    msg_id,
                    message,
                } => {
                    self.streaming = None;
                    if let Some(conv) = self.store.conversation_mut(&conv_id) {
                        if let Some(msg) = conv.messages.iter_mut().find(|m| m.id == msg_id) {
                            msg.error = Some(message);
                        }
                    }
                    self.store.save_conversations();
                }
                BgEvent::TaskUpdate { conv_id, msg_id, token, state, ack, error } => {
                    if !self.streaming.as_ref().is_some_and(|s| s.conv_id == conv_id && s.msg_id == msg_id && Arc::ptr_eq(&s.cancel, &token)) { continue; }
                    let Some(msg) = self.store.conversation_mut(&conv_id).and_then(|c| c.messages.iter_mut().find(|m| m.id == msg_id)) else { continue; };
                    let old = msg.clone();
                    if let Some(state) = state {
                        msg.content = state.summary();
                        msg.task = Some(state);
                    }
                    msg.error = error;
                    let finished = msg.error.is_some() || msg.task.as_ref().is_some_and(|s| s.done());
                    let saved = self.store.checkpoint().is_ok();
                    if !saved {
                        if let Some(m) = self.store.conversation_mut(&conv_id).and_then(|c| c.messages.iter_mut().find(|m| m.id == msg_id)) {
                            *m = old;
                            m.error = Some("未能保存检查点，任务暂停。请检查磁盘。".into());
                        }
                    }
                    if finished || !saved { self.streaming = None; }
                    if let Some(tx) = ack { let _ = tx.send(saved); }
                }
                BgEvent::ModelsFetched { result } => {
                    self.pending_fetch_models = false;
                    match result {
                        Ok(models) => {
                            self.settings_models_text = models.join("\n");
                            self.settings_draft.models = models.clone();
                            if !models.iter().any(|m| m == &self.settings_draft.default_model) {
                                self.settings_draft.default_model =
                                    models.first().cloned().unwrap_or_default();
                            }
                            self.settings_test = Some(TestState::Ok(format!(
                                "连接成功，发现 {} 个模型",
                                models.len()
                            )));
                        }
                        Err(e) => {
                            self.settings_test = Some(TestState::Err(e));
                        }
                    }
                }
                BgEvent::ImageDone {
                    id,
                    prompt,
                    model,
                    size,
                    result,
                } => {
                    self.image_generating = false;
                    match result {
                        Ok(bytes) => {
                            match self.save_generated_image(ctx, &id, &prompt, &model, &size, bytes) {
                                Ok(()) => {
                                    self.image_status = Some("图片已生成并保存到本地".into());
                                    self.image_error = None;
                                }
                                Err(e) => self.image_error = Some(e),
                            }
                        }
                        Err(e) => self.image_error = Some(e),
                    }
                }
            }
        }
    }

    fn save_generated_image(
        &mut self,
        ctx: &egui::Context,
        id: &str,
        prompt: &str,
        model: &str,
        size: &str,
        bytes: Vec<u8>,
    ) -> Result<(), String> {
        let dir = config::images_dir();
        std::fs::create_dir_all(&dir).map_err(|e| format!("创建图片目录失败：{e}"))?;
        let img = image::load_from_memory(&bytes)
            .map_err(|e| format!("模型返回的图片格式无法解析：{e}"))?;
        let rgba = img.to_rgba8();
        let file_name = format!("{id}.png");
        let path = dir.join(&file_name);
        rgba.save(&path)
            .map_err(|e| format!("保存图片失败：{e}"))?;
        let record = ImageRecord {
            id: id.to_string(),
            file: file_name,
            prompt: prompt.to_string(),
            model: model.to_string(),
            size: size.to_string(),
            created_at: now_secs(),
        };
        self.images.insert(0, record.clone());
        self.store.images = self.images.clone();
        self.store.save_images();
        self.load_image_texture(ctx, &record);
        Ok(())
    }

    pub(crate) fn load_image_texture(
        &mut self,
        ctx: &egui::Context,
        record: &ImageRecord,
    ) -> Option<TextureHandle> {
        if let Some(tex) = self.textures.get(&record.id) {
            return Some(tex.clone());
        }
        let path = config::images_dir().join(&record.file);
        let bytes = std::fs::read(path).ok()?;
        let img = image::load_from_memory(&bytes).ok()?;
        let rgba = img.to_rgba8();
        let size = [rgba.width() as usize, rgba.height() as usize];
        let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
        let tex = ctx.load_texture(format!("image_{}", record.id), color_image, egui::TextureOptions::LINEAR);
        self.textures.insert(record.id.clone(), tex.clone());
        Some(tex)
    }

    fn retry_last(&mut self, conv_id: &str) {
        if self.streaming.is_some() {
            self.toast("请等待当前回复结束或先停止", false);
            return;
        }
        let (conv_clone, assistant_id) = {
            let Some(conv) = self.store.conversation_mut(conv_id) else {
                return;
            };
            if let Some(last) = conv.messages.last() {
                if last.role == "assistant" && last.error.is_some() {
                    conv.messages.pop();
                }
            }
            if conv.messages.last().map(|m| m.role.as_str()) != Some("user") {
                self.toast("没有可重试的用户消息", false);
                return;
            }
            let assistant = Message::assistant();
            let assistant_id = assistant.id.clone();
            conv.messages.push(assistant);
            conv.updated_at = now_secs();
            (conv.clone(), assistant_id)
        };
        let job = self.build_chat_job(&conv_clone, &assistant_id);
        self.store.save_conversations();
        let cancel = job.cancel.clone();
        llm::spawn_chat(self.ctx.clone(), self.tx.clone(), job);
        self.streaming = Some(StreamState {
            conv_id: conv_id.to_string(),
            msg_id: assistant_id,
            cancel,
        });
    }

    fn build_chat_job(&self, conv: &Conversation, assistant_id: &str) -> ChatJob {
        let mut history = Vec::new();
        for (index, m) in conv.messages.iter().enumerate() {
            // Never replay a task's source material into ordinary chat or a different provider.
            if m.task.is_some() || (m.role == "user" && conv.messages.get(index + 1).is_some_and(|next| next.task.is_some())) {
                continue;
            }
            if m.role == "assistant" {
                if m.content.trim().is_empty() {
                    continue;
                }
                history.push(ChatMessage {
                    role: "assistant".into(),
                    content: m.content.clone(),
                });
            } else if m.role == "user" {
                let mut text = m.content.clone();
                for att in &m.attachments {
                    text.push_str(&format!("\n\n--- 附件：{} ---\n", att.name));
                    if let Some(content) = &att.content {
                        text.push_str(content);
                    } else {
                        text.push_str("（二进制或过大的文件，未读取文本内容）");
                    }
                }
                history.push(ChatMessage {
                    role: "user".into(),
                    content: text,
                });
            }
        }
        let mut system = self.config.system_prompt.trim().to_string();
        system.push_str(&format!(
            "\n\n当前工作模式：{}（{}）",
            mode_label(&self.config.mode),
            mode_description(&self.config.mode)
        ));
        // Selecting a workspace does not authorize directory enumeration or disclosure.
        ChatJob {
            conv_id: conv.id.clone(),
            msg_id: assistant_id.to_string(),
            base_url: self.config.base_url.clone(),
            api_key: self.config.api_key.clone(),
            model: self.config.model().to_string(),
            system_prompt: system,
            temperature: self.config.temperature,
            history,
            context_tokens: self.config.context_tokens(),
            cancel: Arc::new(AtomicBool::new(false)),
        }
    }

    fn run_task(&mut self, conv_id: &str, msg_id: &str) {
        if self.streaming.is_some() { return self.toast("请先暂停当前任务", false); }
        let Some(conv) = self.store.conversation_mut(conv_id) else { return; };
        let Some(i) = conv.messages.iter().position(|m| m.id == msg_id) else { return; };
        if i == 0 || conv.messages[i-1].role != "user" { return; }
        let user = conv.messages[i-1].clone();
        let Some(state) = conv.messages[i].task.clone() else { return; };
        if state.done() { return; }
        conv.messages[i].error = None;
        if self.store.checkpoint().is_err() { return self.toast("任务无法保存，未发出请求，请检查磁盘", true); }
        let cancel = Arc::new(AtomicBool::new(false));
        self.streaming = Some(StreamState { conv_id: conv_id.into(), msg_id: msg_id.into(), cancel: cancel.clone() });
        crate::harness::spawn(self.ctx.clone(), self.tx.clone(), self.config.clone(), conv_id.into(), msg_id.into(), user, state, cancel);
    }

    fn submit_task(&mut self, prompt: String, conv_id: Option<&str>) {
        let prior = conv_id.and_then(|id| self.store.conversation(id));
        let user = Message::user(&prompt, self.attachments.clone());
        let output = if crate::harness::word_intent(&prompt) {
            let mut dialog = rfd::FileDialog::new().set_title("选择新文件，已有文件不会被覆盖").add_filter("Word", &["docx"]).set_file_name("OpenLab 报告.docx");
            if let Some(ws) = &self.config.workspace { dialog = dialog.set_directory(ws); }
            let Some(path) = dialog.save_file() else { return; };
            Some(path)
        } else { None };
        self.start_task(user, prior.cloned(), output);
    }

    fn start_task(&mut self, user: Message, prior: Option<Conversation>, output: Option<PathBuf>) {
        let prompt = user.content.clone();
        let state = match crate::harness::State::new(&self.config, &user, prior.as_ref(), output) {
            Ok(s) => s, Err(e) => return self.toast(e, true),
        };
        let mut assistant = Message::assistant();
        assistant.content = state.summary();
        assistant.task = Some(state);
        let id = assistant.id.clone();
        let mut conv = prior.unwrap_or_else(|| Conversation::new(Conversation::clean_title(&prompt), self.config.model()));
        let cid = conv.id.clone();
        conv.messages.extend([user, assistant]);
        conv.updated_at = now_secs();
        conv.model = self.config.model().into();
        if let Some(old) = self.store.conversation_mut(&cid) { *old = conv; } else { self.store.insert_conversation(conv); }
        self.store.touch(&cid);
        self.page = Page::Chat(cid.clone());
        self.starter_open = None;
        self.composer.clear();
        self.attachments.clear();
        self.run_task(&cid, &id);
    }

    pub(crate) fn send_message(&mut self, ctx: &egui::Context, conv_id: Option<&str>) {
        let prompt = self.composer.trim().to_string();
        if prompt.is_empty() {
            return;
        }
        if self.streaming.is_some() {
            self.toast("正在生成回复，请稍候或点击停止", false);
            return;
        }
        if let Some(result) = crate::harness::memory_command(&self.config, &prompt) {
            match result { Ok(info) => { self.composer.clear(); self.toast(info, false); }, Err(e) => self.toast(e, true) }
            return;
        }
        if self.config.model().trim().is_empty() || self.config.base_url.trim().is_empty() {
            self.toast("请先在设置中填写服务地址和模型", true);
            self.open_settings(SettingsTab::Models);
            return;
        }
        let bytes = self.attachments.iter().filter_map(|a| a.content.as_ref()).map(String::len).sum::<usize>();
        if bytes + prompt.len() + 16 > self.config.context_tokens().saturating_mul(2).max(65536) {
            self.toast("本次内容超出所选上下文预算，请分段发送或调高上下文档位", true);
            return;
        }
        if crate::harness::requested(&self.config.mode, &prompt, !self.attachments.is_empty()) {
            return self.submit_task(prompt, conv_id);
        }
        let attachments = std::mem::take(&mut self.attachments);
        let conv_id = if let Some(id) = conv_id {
            if self.store.conversation(id).is_some() {
                id.to_string()
            } else {
                let mut conv = Conversation::new(
                    Conversation::clean_title(&prompt),
                    self.config.model(),
                );
                conv.messages
                    .push(Message::user(prompt.clone(), attachments.clone()));
                let id = conv.id.clone();
                self.store.insert_conversation(conv);
                id
            }
        } else {
            let mut conv =
                Conversation::new(Conversation::clean_title(&prompt), self.config.model());
            conv.messages
                .push(Message::user(prompt.clone(), attachments.clone()));
            let id = conv.id.clone();
            self.store.insert_conversation(conv);
            id
        };
        self.composer.clear();
        self.focus_composer = true;
        // Avoid double-adding the user message when the conversation was just created.
        let already_has_user = self
            .store
            .conversation(&conv_id)
            .map(|c| {
                c.messages
                    .last()
                    .map(|m| m.role == "user" && m.content == prompt)
                    .unwrap_or(false)
            })
            .unwrap_or(false);
        let assistant = Message::assistant();
        let assistant_id = assistant.id.clone();
        let model_name = self.config.model().to_string();
        let conv_clone = if let Some(conv) = self.store.conversation_mut(&conv_id) {
            if !already_has_user {
                conv.messages
                    .push(Message::user(prompt.clone(), attachments));
            }
            if conv.title.trim().is_empty() || conv.title == "新任务" {
                conv.title = Conversation::clean_title(&prompt);
            }
            conv.model = model_name.clone();
            conv.updated_at = now_secs();
            conv.messages.push(assistant);
            Some(conv.clone())
        } else {
            None
        };
        if let Some(conv_clone) = conv_clone {
            let job = self.build_chat_job(&conv_clone, &assistant_id);
            self.store.save_conversations();
            self.page = Page::Chat(conv_id.clone());
            self.starter_open = None;
            let cancel = job.cancel.clone();
            llm::spawn_chat(ctx.clone(), self.tx.clone(), job);
            self.streaming = Some(StreamState {
                conv_id,
                msg_id: assistant_id,
                cancel,
            });
            ctx.request_repaint();
        }
    }

    fn stop_streaming(&mut self) {
        if let Some(stream) = self.streaming.take() {
            stream.cancel.store(true, Ordering::Relaxed);
            if let Some(conv) = self.store.conversation_mut(&stream.conv_id) {
                if let Some(msg) = conv.messages.iter_mut().find(|m| m.id == stream.msg_id) {
                    if msg.task.is_some() {
                        msg.error = Some("任务已暂停，可从检查点继续。".into());
                    } else if msg.content.trim().is_empty() {
                        msg.error = Some("已停止生成，可重试。".into());
                    } else {
                        msg.content.push_str("\n\n*（已停止生成）*");
                    }
                }
            }
            self.toast("已停止生成", false);
        }
    }

    fn handle_events_before_draw(&mut self, ctx: &egui::Context) {
        self.handle_dropped_files(ctx);
    }

    fn screenshot_tick(&mut self, ctx: &egui::Context) {
        let Some(path) = self.screenshot_path.clone() else {
            return;
        };
        self.frame_count += 1;
        ctx.request_repaint();
        if !self.shot_requested && self.frame_count >= 60 {
            self.shot_requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }
        if !self.shot_saved {
            let shot = ctx.input(|i| {
                i.events.iter().find_map(|e| {
                    if let egui::Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            });
            if let Some(image) = shot {
                let width = image.size[0];
                let height = image.size[1];
                let mut pixels = Vec::with_capacity(width * height * 4);
                for px in &image.pixels {
                    let [r, g, b, a] = px.to_array();
                    pixels.extend_from_slice(&[r, g, b, a]);
                }
                if let Some(parent) = path.parent() {
                    if !parent.as_os_str().is_empty() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                }
                match image::save_buffer_with_format(
                    &path,
                    &pixels,
                    width as u32,
                    height as u32,
                    image::ColorType::Rgba8,
                    image::ImageFormat::Png,
                ) {
                    Ok(()) => {
                        self.shot_saved = true;
                    }
                    Err(e) => {
                        eprintln!("failed to save screenshot: {e}");
                        self.shot_saved = true;
                    }
                }
            }
        }
        if self.shot_saved && self.frame_count >= 120 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for OpenLabApp {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if let Some(mirror) = &mut self.mirror { mirror.raw(ctx, raw); }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_events(ctx);
        if self.last_theme != Some(self.config.theme) {
            theme::apply_theme(ctx, self.config.theme);
            self.last_theme = Some(self.config.theme);
        }
        self.handle_events_before_draw(ctx);
        let pal = theme::palette(self.config.theme);
        let time = ctx.input(|i| i.time);

        egui::CentralPanel::default()
            .frame(Frame::new().fill(pal.sidebar).inner_margin(Margin::same(0)))
            .show(ctx, |ui| {
                let screen = ui.max_rect();
                self.paint_background(ui, screen, &pal);
                self.draw_sidebar(ui, screen, &pal);
                self.draw_main(ui, screen, &pal);
                self.draw_model_menu(ui, &pal);
                if self.settings_open {
                    pages::draw_settings(self, ctx, ui, &pal);
                }
                self.draw_confirm_delete(ui, &pal);
                self.draw_confirm_clear(ui, &pal);
                self.draw_toast(ui, &pal, time);
            });

        self.document_editor(ctx);
        if self.streaming.is_some() {
            ctx.request_repaint_after(Duration::from_millis(90));
        }
        if self.toast.is_some() {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
        self.screenshot_tick(ctx);
        if let Some(mirror) = &self.mirror { mirror.tick(ctx); }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.screenshot_path.is_some() { return; }
        self.stop_streaming();
        self.config.save();
        self.store.save_conversations();
        self.store.save_images();
    }
}

impl OpenLabApp {
    fn document_editor(&mut self, ctx: &egui::Context) {
        let Some((name, text)) = &mut self.document else { return };
        let mut close = false;
        let mut result = None;
        egui::Modal::new(egui::Id::new("document_editor")).show(ctx, |ui| {
            ui.set_width((ctx.screen_rect().width() - 80.).min(700.));
            ui.heading("编辑并另存为");
            ui.label(format!("{name} · {} 字符", text.chars().count()));
            ui.label("只保存文字，不保留原排版。编辑不会改变附件，若要发送修改稿，请保存后重新添加。");
            ui.separator();
            ScrollArea::vertical().max_height(ctx.screen_rect().height() * 0.53).show(ui, |ui| {
                ui.add(egui::TextEdit::multiline(text).desired_width(f32::INFINITY).desired_rows(12).font(theme::font(15.)));
            });
            ui.separator();
            ui.horizontal(|ui| {
                for (label, ext) in [("另存为 Word", "docx"), ("Markdown", "md"), ("纯文本", "txt")] {
                    if ui.button(label).clicked() {
                        if let Some(mut path) = rfd::FileDialog::new().add_filter(label, &[ext]).set_file_name(format!("整理稿.{ext}")).save_file() {
                            path.set_extension(ext);
                            result = Some(crate::documents::save(&path, text));
                        }
                    }
                }
                if ui.button("关闭并放弃编辑").clicked() { close = true; }
            });
        });
        match result {
            Some(Ok(())) => { close = true; self.toast("已另存为新文档", false); }
            Some(Err(e)) => self.toast(e, true),
            None => {}
        }
        if close { self.document = None; }
    }

    fn paint_background(&self, ui: &Ui, screen: Rect, pal: &Palette) {
        ui.painter().rect_filled(screen, CornerRadius::ZERO, pal.sidebar);
    }

    fn draw_sidebar(&mut self, ui: &mut Ui, screen: Rect, pal: &Palette) {
        if !self.sidebar_open {
            return;
        }
        let width = self.sidebar_width.clamp(config::SIDEBAR_MIN, config::SIDEBAR_MAX);
        let side_rect = Rect::from_min_max(
            Pos2::new(screen.left(), screen.top()),
            Pos2::new(screen.left() + width, screen.bottom()),
        );
        ui.painter()
            .rect_filled(side_rect, CornerRadius::ZERO, pal.sidebar);
        let inner = Rect::from_min_max(
            Pos2::new(side_rect.left() + 8.0, side_rect.top() + 8.0),
            Pos2::new(side_rect.right() - 8.0, side_rect.bottom() - 6.0),
        );
        let mut side_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::top_down(Align::LEFT)),
        );
        side_ui.set_clip_rect(side_rect);
        side_ui.set_width(inner.width());

        // Brand row.
        let (brand_row, _) =
            side_ui.allocate_exact_size(Vec2::new(inner.width(), 40.0), Sense::click());
        let mark_rect = Rect::from_min_size(
            Pos2::new(brand_row.left() + 2.0, brand_row.center().y - 14.0),
            Vec2::splat(28.0),
        );
        side_ui
            .painter()
            .rect_filled(mark_rect, CornerRadius::same(8), pal.primary);
        icons::paint(
            side_ui.painter(),
            mark_rect.shrink(6.5),
            Icon::Spark,
            pal.primary_fg,
            1.45,
        );
        let name_x = mark_rect.right() + 9.0;
        side_ui.painter().text(
            Pos2::new(name_x, brand_row.center().y - 7.0),
            Align2::LEFT_CENTER,
            APP_NAME,
            theme::bold_font(15.0),
            pal.fg,
        );
        side_ui.painter().text(
            Pos2::new(name_x, brand_row.center().y + 8.0),
            Align2::LEFT_CENTER,
            "开源科研台",
            theme::font(11.0),
            pal.muted_fg,
        );
        // Collapse button on the right of the brand row.
        let collapse_rect = Rect::from_center_size(
            Pos2::new(brand_row.right() - 14.0, brand_row.center().y),
            Vec2::splat(28.0),
        );
        let collapse = side_ui.interact(
            collapse_rect,
            side_ui.id().with("collapse_sidebar"),
            Sense::click(),
        );
        if collapse.hovered() {
            side_ui
                .painter()
                .rect_filled(collapse_rect, CornerRadius::same(8), pal.hover);
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        icons::paint(
            side_ui.painter(),
            collapse_rect.shrink(7.0),
            Icon::Sidebar,
            if collapse.hovered() { pal.fg } else { pal.muted_fg },
            1.55,
        );
        if collapse.clicked() {
            self.sidebar_open = false;
            self.config.sidebar_open = false;
            self.config.save();
        }
        side_ui.add_space(4.0);

        // New task primary row.
        let home_active = self.page == Page::Home;
        if ui::icon_text_button(
            &mut side_ui,
            pal,
            Icon::Compose,
            "新任务",
            inner.width(),
            34.0,
            home_active,
            false,
        )
        .clicked()
        {
            self.new_task();
        }
        side_ui.add_space(2.0);

        let nav_items: [(&str, Icon, Page); 3] = [
            ("图像生成", Icon::Image, Page::Images),
            ("主机", Icon::Server, Page::Hosts),
            ("技能", Icon::Spark, Page::Skills),
        ];
        for (label, icon, target) in nav_items {
            let active = self.page == target;
            if ui::icon_text_button(
                &mut side_ui,
                pal,
                icon,
                label,
                inner.width(),
                32.0,
                active,
                false,
            )
            .clicked()
            {
                self.navigate(target);
                if self.page == Page::Images {
                    self.image_error = None;
                }
            }
        }
        let more_items: [(&str, Icon, Page); 2] = [
            ("团队", Icon::Users, Page::Team),
            ("实验室", Icon::Flask, Page::Lab),
        ];
        for (label, icon, target) in more_items {
            let active = self.page == target;
            if ui::icon_text_button(
                &mut side_ui,
                pal,
                icon,
                label,
                inner.width(),
                32.0,
                active,
                false,
            )
            .clicked()
            {
                self.navigate(target);
            }
        }
        if ui::icon_text_button(
            &mut side_ui,
            pal,
            Icon::Help,
            "帮助",
            inner.width(),
            32.0,
            false,
            false,
        )
        .clicked()
        {
            self.open_settings(SettingsTab::About);
        }

        side_ui.add_space(8.0);
        // Task section header and filters.
        side_ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(
                RichText::new("任务")
                    .font(theme::bold_font(13.0))
                    .color(pal.fg),
            );
            ui.add_space(2.0);
            let filters = [
                (TaskFilter::All, "全部"),
                (TaskFilter::Mine, "我的"),
                (TaskFilter::Attention, "待处理"),
            ];
            for (f, label) in filters {
                let active = self.task_filter == f;
                let font = theme::font(12.0);
                let w = measure_text(ui.painter(), label, font.clone()).x + 14.0;
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 24.0), Sense::click());
                let hovered = resp.hovered();
                if active || hovered {
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::same(6),
                        if active { pal.selected } else { pal.hover },
                    );
                }
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    label,
                    font,
                    if active { pal.fg } else { pal.muted_fg },
                );
                if resp.clicked() {
                    self.task_filter = f;
                }
            }
        });
        side_ui.add_space(4.0);
        // Search field.
        ui::text_field(
            &mut side_ui,
            pal,
            &mut self.search,
            "搜索任务",
            inner.width(),
            30.0,
            false,
            false,
            "task_search",
        );
        side_ui.add_space(4.0);

        // Leave room for footer status card and user row.
        let footer_h = 104.0;
        let list_h = (side_ui.available_height() - footer_h).max(64.0);
        let rows = self.filtered_rows();
        let mut open_id: Option<String> = None;
        let mut delete_id: Option<String> = None;
        side_ui.allocate_ui_with_layout(
            Vec2::new(inner.width(), list_h),
            Layout::top_down(Align::LEFT),
            |ui| {
                ScrollArea::vertical()
                    .id_salt("task_list_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        if rows.is_empty() {
                            let (rect, _) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 96.0),
                                Sense::hover(),
                            );
                            ui.painter().rect_filled(rect, CornerRadius::same(12), pal.card_alt);
                            ui.painter().rect_stroke(
                                rect,
                                CornerRadius::same(12),
                                Stroke::new(1.0_f32, pal.border),
                                StrokeKind::Inside,
                            );
                            let title = if self.search.trim().is_empty() {
                                "还没有任务"
                            } else {
                                "没有符合条件的任务"
                            };
                            ui.painter().text(
                                Pos2::new(rect.center().x, rect.center().y - 9.0),
                                Align2::CENTER_CENTER,
                                title,
                                theme::font(13.0),
                                pal.fg,
                            );
                            ui.painter().text(
                                Pos2::new(rect.center().x, rect.center().y + 11.0),
                                Align2::CENTER_CENTER,
                                if self.search.trim().is_empty() {
                                    "在上方描述要做的事，开始第一个任务"
                                } else {
                                    "试试其他关键词"
                                },
                                theme::font(11.5),
                                pal.muted_fg,
                            );
                            return;
                        }
                        for row in &rows {
                            let selected = self.current_conv_id() == Some(row.id.as_str());
                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::click());
                            let hovered = resp.hovered();
                            if selected || hovered {
                                ui.painter().rect_filled(
                                    rect,
                                    CornerRadius::same(8),
                                    if selected { pal.selected } else { pal.hover },
                                );
                            }
                            let icon_rect = Rect::from_center_size(
                                Pos2::new(rect.left() + 15.0, rect.center().y),
                                Vec2::splat(15.0),
                            );
                            icons::paint(
                                ui.painter(),
                                icon_rect,
                                if row.attention {
                                    Icon::Alert
                                } else {
                                    Icon::Message
                                },
                                if row.attention {
                                    pal.amber
                                } else if selected {
                                    pal.fg
                                } else {
                                    pal.muted_fg
                                },
                                1.45,
                            );
                            let time_str = format_relative(row.updated_at);
                            let time_font = theme::font(11.0);
                            let time_w = measure_text(ui.painter(), &time_str, time_font.clone()).x;
                            let show_delete = hovered && !selected;
                            let right_reserve = if show_delete { 26.0 } else { time_w + 10.0 };
                            let title_rect = Rect::from_min_max(
                                Pos2::new(rect.left() + 28.0, rect.top()),
                                Pos2::new(rect.right() - right_reserve, rect.bottom()),
                            );
                            let title = fit_text(
                                ui.painter(),
                                &row.title,
                                theme::font(13.0),
                                title_rect.width(),
                            );
                            ui.painter().text(
                                Pos2::new(title_rect.left(), rect.center().y),
                                Align2::LEFT_CENTER,
                                title,
                                theme::font(13.0),
                                if selected { pal.fg } else { pal.fg },
                            );
                            if show_delete {
                                let del_rect = Rect::from_center_size(
                                    Pos2::new(rect.right() - 15.0, rect.center().y),
                                    Vec2::splat(22.0),
                                );
                                let del = ui.interact(
                                    del_rect,
                                    ui.id().with(("delete_task", &row.id)),
                                    Sense::click(),
                                );
                                if del.hovered() {
                                    ui.painter().rect_filled(
                                        del_rect,
                                        CornerRadius::same(6),
                                        pal.card,
                                    );
                                }
                                icons::paint(
                                    ui.painter(),
                                    del_rect.shrink(5.0),
                                    Icon::Trash,
                                    if del.hovered() { pal.danger } else { pal.muted_fg },
                                    1.35,
                                );
                                if del.clicked() {
                                    delete_id = Some(row.id.clone());
                                }
                            } else {
                                ui.painter().text(
                                    Pos2::new(rect.right() - 6.0, rect.center().y),
                                    Align2::RIGHT_CENTER,
                                    time_str,
                                    time_font,
                                    pal.muted_fg,
                                );
                            }
                            if resp.clicked() && delete_id.is_none() {
                                open_id = Some(row.id.clone());
                            }
                        }
                    });
            },
        );
        if let Some(id) = delete_id {
            self.confirm_delete = Some(id);
        } else if let Some(id) = open_id {
            self.open_conversation(id);
        }

        // Footer: local status card + user row.
        side_ui.add_space(4.0);
        let (status_rect, status_resp) =
            side_ui.allocate_exact_size(Vec2::new(inner.width(), 52.0), Sense::click());
        let hovered = status_resp.hovered();
        ui::shadow_rect(
            side_ui.painter(),
            status_rect,
            12,
            if hovered { pal.hover } else { pal.card },
            pal.border,
            pal.shadow,
        );
        let icon_rect = Rect::from_center_size(
            Pos2::new(status_rect.left() + 24.0, status_rect.center().y),
            Vec2::splat(18.0),
        );
        icons::paint(side_ui.painter(), icon_rect, Icon::Shield, pal.green, 1.5);
        side_ui.painter().text(
            Pos2::new(status_rect.left() + 42.0, status_rect.center().y - 8.0),
            Align2::LEFT_CENTER,
            "内网可用",
            theme::font(12.5),
            pal.fg,
        );
        side_ui.painter().text(
            Pos2::new(status_rect.left() + 42.0, status_rect.center().y + 8.0),
            Align2::LEFT_CENTER,
            "无需登录 · 数据保存在本机",
            theme::font(10.8),
            pal.muted_fg,
        );
        if status_resp.clicked() {
            self.navigate(Page::Hosts);
        }
        side_ui.add_space(4.0);

        let (user_rect, user_resp) =
            side_ui.allocate_exact_size(Vec2::new(inner.width(), 40.0), Sense::click());
        if user_resp.hovered() {
            side_ui
                .painter()
                .rect_filled(user_rect, CornerRadius::same(10), pal.hover);
        }
        let avatar = Rect::from_center_size(
            Pos2::new(user_rect.left() + 18.0, user_rect.center().y),
            Vec2::splat(28.0),
        );
        side_ui.painter().circle_filled(avatar.center(), 14.0, pal.primary);
        let initial = self
            .config
            .display_name
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "L".into());
        side_ui.painter().text(
            avatar.center(),
            Align2::CENTER_CENTER,
            initial,
            theme::bold_font(12.5),
            pal.primary_fg,
        );
        let name = fit_text(
            side_ui.painter(),
            &self.config.display_name,
            theme::font(13.0),
            user_rect.width() - 80.0,
        );
        side_ui.painter().text(
            Pos2::new(user_rect.left() + 39.0, user_rect.center().y - 7.0),
            Align2::LEFT_CENTER,
            name,
            theme::font(13.0),
            pal.fg,
        );
        side_ui.painter().text(
            Pos2::new(user_rect.left() + 39.0, user_rect.center().y + 8.0),
            Align2::LEFT_CENTER,
            "本地模式",
            theme::font(10.8),
            pal.muted_fg,
        );
        let gear_rect = Rect::from_center_size(
            Pos2::new(user_rect.right() - 16.0, user_rect.center().y),
            Vec2::splat(28.0),
        );
        let gear = side_ui.interact(
            gear_rect,
            side_ui.id().with("open_settings_footer"),
            Sense::click(),
        );
        if gear.hovered() {
            side_ui
                .painter()
                .rect_filled(gear_rect, CornerRadius::same(8), pal.card);
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        icons::paint(
            side_ui.painter(),
            gear_rect.shrink(7.0),
            Icon::Settings,
            if gear.hovered() { pal.fg } else { pal.muted_fg },
            1.5,
        );
        if gear.clicked() {
            self.open_settings(SettingsTab::Models);
        } else if user_resp.clicked() {
            self.navigate(Page::Team);
        }

        // Drag handle at the sidebar's right edge.
        let handle = Rect::from_min_max(
            Pos2::new(side_rect.right() - 3.0, side_rect.top()),
            Pos2::new(side_rect.right() + 3.0, side_rect.bottom()),
        );
        let drag = ui.interact(
            handle,
            ui.id().with("sidebar_resize_handle"),
            Sense::drag(),
        );
        if drag.hovered() || drag.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        if drag.dragged() {
            self.sidebar_width =
                (self.sidebar_width + drag.drag_delta().x).clamp(config::SIDEBAR_MIN, config::SIDEBAR_MAX);
            self.config.sidebar_width = self.sidebar_width;
            self.sidebar_dragging = true;
        }
        if drag.drag_stopped() && self.sidebar_dragging {
            self.sidebar_dragging = false;
            self.config.save();
        }
    }

    fn filtered_rows(&self) -> Vec<ConvRow> {
        let query = self.search.trim().to_lowercase();
        let mut rows: Vec<ConvRow> = self
            .store
            .conversations
            .iter()
            .filter(|c| {
                if !query.is_empty() && !c.title.to_lowercase().contains(&query) {
                    return false;
                }
                match self.task_filter {
                    TaskFilter::All | TaskFilter::Mine => true,
                    TaskFilter::Attention => c.has_attention(),
                }
            })
            .map(|c| ConvRow {
                id: c.id.clone(),
                title: if c.title.trim().is_empty() {
                    "新任务".into()
                } else {
                    c.title.clone()
                },
                updated_at: c.updated_at,
                attention: c.has_attention(),
            })
            .collect();
        rows.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        rows
    }

    fn draw_main(&mut self, ui: &mut Ui, screen: Rect, pal: &Palette) {
        let left = if self.sidebar_open {
            self.sidebar_width.clamp(config::SIDEBAR_MIN, config::SIDEBAR_MAX) + 8.0
        } else {
            8.0
        };
        let card = Rect::from_min_max(
            Pos2::new(screen.left() + left, screen.top() + 8.0),
            Pos2::new(screen.right() - 8.0, screen.bottom() - 8.0),
        );
        if card.width() < 100.0 || card.height() < 100.0 {
            return;
        }
        ui::shadow_rect(ui.painter(), card, 24, pal.card, pal.border, pal.shadow);
        let mut main_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(card)
                .layout(Layout::top_down(Align::LEFT)),
        );
        main_ui.set_clip_rect(card.shrink(1.0));
        main_ui.set_width(card.width());

        let header_rect = Rect::from_min_max(
            card.min,
            Pos2::new(card.right(), card.top() + 56.0),
        );
        self.draw_header(&mut main_ui, header_rect, pal);

        let body_rect = Rect::from_min_max(
            Pos2::new(card.left(), header_rect.bottom()),
            Pos2::new(card.right(), card.bottom()),
        );
        match self.page.clone() {
            Page::Home => self.draw_home(&mut main_ui, body_rect, pal),
            Page::Chat(id) => {
                if self.store.conversation(&id).is_some() {
                    self.draw_chat(&mut main_ui, body_rect, pal, &id);
                } else {
                    self.page = Page::Home;
                }
            }
            Page::Images => pages::draw_images(self, &mut main_ui, body_rect, pal),
            Page::Hosts => pages::draw_hosts(self, &mut main_ui, body_rect, pal),
            Page::Skills => pages::draw_skills(self, &mut main_ui, body_rect, pal),
            Page::Team => pages::draw_team(self, &mut main_ui, body_rect, pal),
            Page::Lab => pages::draw_lab(self, &mut main_ui, body_rect, pal),
        }
    }

    fn page_title(&self) -> String {
        match &self.page {
            Page::Home => String::new(),
            Page::Chat(id) => self
                .store
                .conversation(id)
                .map(|c| c.title.clone())
                .unwrap_or_else(|| "新任务".into()),
            Page::Images => "图像生成".into(),
            Page::Hosts => "主机".into(),
            Page::Skills => "技能".into(),
            Page::Team => "团队".into(),
            Page::Lab => "实验室".into(),
        }
    }

    fn draw_header(&mut self, ui: &mut Ui, rect: Rect, pal: &Palette) {
        let mut header_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(rect.shrink2(Vec2::new(10.0, 0.0)))
                .layout(Layout::left_to_right(Align::Center)),
        );
        header_ui.set_clip_rect(rect);
        if !self.sidebar_open {
            if ui::icon_button(&mut header_ui, pal, Icon::Sidebar, 30.0, false)
                .on_hover_text("打开侧栏")
                .clicked()
            {
                self.sidebar_open = true;
                self.config.sidebar_open = true;
                self.config.save();
            }
            header_ui.add_space(2.0);
        }
        let title = self.page_title();
        if !title.is_empty() {
            let font = theme::bold_font(14.0);
            let available = (header_ui.available_width() - 300.0).max(80.0);
            let t = fit_text(header_ui.painter(), &title, font.clone(), available);
            header_ui.label(RichText::new(t).font(font).color(pal.fg));
        }
        header_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if ui::icon_button(ui, pal, Icon::Settings, 30.0, false)
                .on_hover_text("设置")
                .clicked()
            {
                self.open_settings(SettingsTab::Models);
            }
            // Endpoint status pill.
            let provider = config::Preset::from_key(&self.config.provider);
            let label = format!(
                "{} · {}",
                provider.label(),
                self.config.model()
            );
            let font = theme::font(12.0);
            let max_w = 196.0;
            let text = fit_text(ui.painter(), &label, font.clone(), max_w - 44.0);
            let w = measure_text(ui.painter(), &text, font.clone()).x + 46.0;
            let (pill_rect, pill_resp) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::click());
            let hovered = pill_resp.hovered();
            ui.painter().rect_filled(
                pill_rect,
                CornerRadius::same(14),
                if hovered { pal.hover } else { pal.card_alt },
            );
            ui.painter().rect_stroke(
                pill_rect,
                CornerRadius::same(14),
                Stroke::new(1.0_f32, pal.border),
                StrokeKind::Inside,
            );
            let dot_color = match &self.settings_test {
                Some(TestState::Ok(_)) => pal.green,
                Some(TestState::Err(_)) => pal.danger,
                _ => pal.muted_fg,
            };
            ui::paint_status_dot(
                ui.painter(),
                Pos2::new(pill_rect.left() + 14.0, pill_rect.center().y),
                dot_color,
            );
            ui.painter().text(
                Pos2::new(pill_rect.left() + 24.0, pill_rect.center().y),
                Align2::LEFT_CENTER,
                text,
                font,
                pal.sidebar_fg,
            );
            if pill_resp.clicked() {
                self.open_settings(SettingsTab::Models);
            }
            if matches!(self.page, Page::Chat(_)) && ui::icon_button(ui, pal, Icon::FileText, 30.0, self.info_panel_open)
                .on_hover_text("任务信息")
                .clicked()
            {
                self.info_panel_open = !self.info_panel_open;
            }
            if !matches!(self.page, Page::Home) {
                if ui::icon_button(ui, pal, Icon::Compose, 30.0, false)
                    .on_hover_text("新任务")
                    .clicked()
                {
                    self.new_task();
                }
            }
        });
    }

    fn draw_home(&mut self, ui: &mut Ui, rect: Rect, pal: &Palette) {
        let reserved = if self.attachments.is_empty() { 114.0 } else { 154.0 };
        let content_rect = Rect::from_min_max(
            rect.min,
            Pos2::new(rect.right(), (rect.bottom() - reserved).max(rect.top() + 80.0)),
        );
        if let Some(kind) = self.starter_open {
            self.draw_starter_detail(ui, content_rect, pal, kind);
        } else {
            self.draw_home_landing(ui, content_rect, pal);
        }
        let composer_rect = Rect::from_min_max(
            Pos2::new(rect.left(), content_rect.bottom()),
            rect.max,
        );
        self.draw_composer(ui, composer_rect, pal, None);
    }

    fn draw_home_landing(&mut self, ui: &mut Ui, rect: Rect, pal: &Palette) {
        let hour = chrono::Local::now().hour();
        let greeting = if hour < 6 {
            "晚上好"
        } else if hour < 12 {
            "早上好"
        } else if hour < 18 {
            "下午好"
        } else {
            "晚上好"
        };
        let col_w = 672.0_f32.min((rect.width() - 48.0).max(360.0));
        let x0 = rect.center().x - col_w * 0.5;
        let top_pad = (rect.height() * 0.11).clamp(24.0, 96.0);
        let title_y = rect.top() + top_pad;
        ui.painter().text(
            Pos2::new(x0, title_y),
            Align2::LEFT_TOP,
            format!("{greeting}，{}", self.config.display_name),
            theme::bold_font(30.0),
            pal.fg,
        );
        ui.painter().text(
            Pos2::new(x0, title_y + 44.0),
            Align2::LEFT_TOP,
            "我是 OpenLab 科研助手，为推理、计算和端到端的研究任务而设计。",
            theme::font(15.0),
            pal.muted_fg,
        );
        let grid_top = title_y + 92.0;
        let avail_h = (rect.bottom() - grid_top - 14.0).max(240.0);
        let card_h = avail_h.min(336.0);
        let gap = 10.0;
        let left_w = ((col_w - gap) * 1.25 / 2.25).floor();
        let right_w = col_w - gap - left_w;
        let research_rect = Rect::from_min_size(Pos2::new(x0, grid_top), Vec2::new(left_w, card_h));
        let small_h = ((card_h - gap) * 0.5).floor();
        let guides_rect =
            Rect::from_min_size(Pos2::new(x0 + left_w + gap, grid_top), Vec2::new(right_w, small_h));
        let handoff_rect = Rect::from_min_size(
            Pos2::new(x0 + left_w + gap, grid_top + small_h + gap),
            Vec2::new(right_w, card_h - small_h - gap),
        );
        let mut picked: Option<StarterKind> = None;
        if self.starter_card(
            ui,
            research_rect,
            pal,
            StarterKind::Research,
            "研究",
            "RESEARCH",
            "从文献综述到论文复现，看完整做完的研究任务",
            false,
        ) {
            picked = Some(StarterKind::Research);
        }
        if self.starter_card(
            ui,
            guides_rect,
            pal,
            StarterKind::Guides,
            "指南",
            "HOW-TO",
            "信源检索、模型选择、图像生成怎么用",
            true,
        ) {
            picked = Some(StarterKind::Guides);
        }
        if self.starter_card(
            ui,
            handoff_rect,
            pal,
            StarterKind::Handoff,
            "接力",
            "HANDOFF",
            "在已有项目里继续你之前的任务",
            true,
        ) {
            picked = Some(StarterKind::Handoff);
        }
        if let Some(kind) = picked {
            self.starter_open = Some(kind);
        }
    }

    fn starter_card(
        &self,
        ui: &mut Ui,
        rect: Rect,
        pal: &Palette,
        kind: StarterKind,
        title: &str,
        eyebrow: &str,
        line: &str,
        compact: bool,
    ) -> bool {
        let resp = ui.interact(
            rect,
            ui.id().with(("starter_card", eyebrow)),
            Sense::click(),
        );
        let hovered = resp.hovered();
        let fill = if hovered {
            if pal.dark {
                Color32::from_rgb(0x2B, 0x2B, 0x2B)
            } else {
                Color32::from_rgb(0xEF, 0xEF, 0xEF)
            }
        } else {
            pal.card_alt
        };
        ui.painter().rect_filled(rect, CornerRadius::same(24), fill);
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(24),
            Stroke::new(1.0_f32, if hovered { pal.border } else { pal.card_alt }),
            StrokeKind::Inside,
        );
        let pad = 20.0;
        let title_font = theme::bold_font(17.0);
        ui.painter().text(
            Pos2::new(rect.left() + pad, rect.top() + pad + 2.0),
            Align2::LEFT_TOP,
            title,
            title_font.clone(),
            pal.fg,
        );
        let title_w = measure_text(ui.painter(), title, title_font.clone()).x;
        ui.painter().text(
            Pos2::new(rect.left() + pad + title_w + 8.0, rect.top() + pad + 10.0),
            Align2::LEFT_TOP,
            eyebrow,
            theme::font(10.5),
            pal.muted_fg,
        );
        let max_text_w = if compact {
            (rect.width() * 0.46).max(96.0)
        } else {
            (rect.width() * 0.58).min(320.0)
        };
        let line_font = theme::font(if compact { 12.4 } else { 13.0 });
        let galley = ui
            .painter()
            .layout(line.to_owned(), line_font, pal.muted_fg, max_text_w - 2.0);
        ui.painter().galley(
            Pos2::new(rect.left() + pad, rect.top() + pad + 31.0),
            galley,
            pal.muted_fg,
        );
        self.paint_starter_art(ui.painter(), rect, pal, kind);
        if hovered {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        resp.clicked()
    }

    fn paint_starter_art(&self, painter: &egui::Painter, rect: Rect, pal: &Palette, kind: StarterKind) {
        let paper = if pal.dark {
            Color32::from_rgb(0x35, 0x39, 0x40)
        } else {
            Color32::from_rgb(0xFF, 0xFF, 0xFF)
        };
        let tint = if pal.dark {
            Color32::from_rgb(0x4A, 0x50, 0x5A)
        } else {
            Color32::from_rgb(0xDD, 0xE2, 0xE8)
        };
        let ink = if pal.dark {
            Color32::from_rgb(0x9A, 0xA4, 0xB2)
        } else {
            Color32::from_rgb(0x4B, 0x55, 0x63)
        };
        let stroke = Stroke::new(1.15_f32, ink);
        let faint = Stroke::new(0.9_f32, ink.gamma_multiply(0.55));
        match kind {
            StarterKind::Research => {
                let c = Pos2::new(rect.center().x + rect.width() * 0.07, rect.top() + rect.height() * 0.69);
                let r = (rect.width() * 0.24).min(rect.height() * 0.27).clamp(42.0, 92.0);
                // dotted orbit
                for i in 0..38 {
                    let a = i as f32 / 38.0 * std::f32::consts::TAU;
                    if i % 2 == 0 {
                        let p1 = c + Vec2::new(a.cos() * (r * 1.32), a.sin() * (r * 0.72));
                        let p2 = c + Vec2::new((a + 0.05).cos() * (r * 1.32), (a + 0.05).sin() * (r * 0.72));
                        painter.line_segment([p1, p2], Stroke::new(0.85_f32, ink.gamma_multiply(0.4)));
                    }
                }
                painter.circle_filled(c + Vec2::new(8.0, 7.0), r, tint);
                painter.circle_filled(c, r, paper);
                painter.circle_stroke(c, r, stroke);
                painter.circle_stroke(c, r * 0.9, faint);
                painter.circle_stroke(c, r * 0.78, Stroke::new(0.7_f32, ink.gamma_multiply(0.35)));
                // compass star
                for i in 0..4 {
                    let a = i as f32 * std::f32::consts::FRAC_PI_2 + 0.18;
                    let tip = c + Vec2::new(a.cos(), a.sin()) * r * 0.68;
                    let left = c + Vec2::new((a + 0.5).cos(), (a + 0.5).sin()) * r * 0.15;
                    let right = c + Vec2::new((a - 0.5).cos(), (a - 0.5).sin()) * r * 0.15;
                    painter.add(egui::Shape::convex_polygon(
                        vec![c, left, tip, right],
                        if i % 2 == 0 { ink } else { tint },
                        Stroke::new(0.7_f32, ink),
                    ));
                }
                painter.circle_filled(c, r * 0.07, paper);
                painter.circle_filled(c, r * 0.03, ink);
                // little letters
                painter.text(c + Vec2::new(0.0, -r * 0.83), Align2::CENTER_CENTER, "N", theme::font(10.0), ink);
                painter.text(c + Vec2::new(r * 0.84, 0.0), Align2::CENTER_CENTER, "E", theme::font(8.5), ink.gamma_multiply(0.75));
                painter.text(c + Vec2::new(0.0, r * 0.86), Align2::CENTER_CENTER, "S", theme::font(8.5), ink.gamma_multiply(0.75));
                painter.text(c + Vec2::new(-r * 0.84, 0.0), Align2::CENTER_CENTER, "W", theme::font(8.5), ink.gamma_multiply(0.75));
                // floating cards
                let card1 = Rect::from_min_size(
                    Pos2::new(rect.left() + rect.width() * 0.1, rect.top() + rect.height() * 0.56),
                    Vec2::new(54.0, 36.0),
                );
                painter.rect_filled(card1.translate(Vec2::new(4.0, 4.0)), CornerRadius::same(5), tint);
                painter.rect_filled(card1, CornerRadius::same(5), paper);
                painter.rect_stroke(card1, CornerRadius::same(5), faint, StrokeKind::Inside);
                for i in 0..3 {
                    let y = card1.top() + 10.0 + i as f32 * 7.0;
                    painter.line_segment(
                        [Pos2::new(card1.left() + 8.0, y), Pos2::new(card1.right() - (10.0 + i as f32 * 6.0), y)],
                        Stroke::new(0.8_f32, ink.gamma_multiply(0.55)),
                    );
                }
                // small satellite
                painter.circle_filled(Pos2::new(rect.right() - 44.0, rect.top() + 70.0), 9.0, paper);
                painter.circle_stroke(Pos2::new(rect.right() - 44.0, rect.top() + 70.0), 9.0, stroke);
                painter.line_segment(
                    [Pos2::new(rect.right() - 61.0, rect.top() + 70.0), Pos2::new(rect.right() - 27.0, rect.top() + 70.0)],
                    Stroke::new(1.4_f32, ink),
                );
                // sparkles
                for (sx, sy, sz) in [(0.22, 0.22, 4.0), (0.82, 0.34, 3.0), (0.12, 0.78, 3.0)] {
                    let p = Pos2::new(rect.left() + rect.width() * sx, rect.top() + rect.height() * sy);
                    painter.line_segment([p - Vec2::new(sz, 0.0), p + Vec2::new(sz, 0.0)], faint);
                    painter.line_segment([p - Vec2::new(0.0, sz), p + Vec2::new(0.0, sz)], faint);
                }
            }
            StarterKind::Guides => {
                let w = (rect.width() * 0.36).min(108.0);
                let h = (w * 0.74).clamp(68.0, 96.0);
                let win = Rect::from_min_size(
                    Pos2::new(rect.right() - w - 18.0, rect.bottom() - h - 14.0),
                    Vec2::new(w, h),
                );
                painter.rect_filled(win.translate(Vec2::new(4.0, 4.0)), CornerRadius::same(7), tint);
                painter.rect_filled(win, CornerRadius::same(7), paper);
                painter.rect_stroke(win, CornerRadius::same(7), stroke, StrokeKind::Inside);
                painter.line_segment(
                    [Pos2::new(win.left() + 1.0, win.top() + 16.0), Pos2::new(win.right() - 1.0, win.top() + 16.0)],
                    faint,
                );
                for i in 0..3 {
                    painter.circle_filled(
                        Pos2::new(win.left() + 10.0 + i as f32 * 6.0, win.top() + 8.0),
                        1.5,
                        ink.gamma_multiply(0.6),
                    );
                }
                for i in 0..3 {
                    let y = win.top() + 28.0 + i as f32 * 9.0;
                    painter.line_segment(
                        [Pos2::new(win.left() + 10.0, y), Pos2::new(win.right() - 18.0 - i as f32 * 10.0, y)],
                        Stroke::new(1.0_f32, ink.gamma_multiply(0.5)),
                    );
                }
                // cursor arrow
                let p = Pos2::new(win.right() - 24.0, win.bottom() - 24.0);
                painter.add(egui::Shape::convex_polygon(
                    vec![p, p + Vec2::new(0.0, 13.0), p + Vec2::new(3.6, 9.6), p + Vec2::new(9.0, 8.6)],
                    ink,
                    Stroke::new(0.8_f32, paper),
                ));
                // spark
                let sp = Pos2::new(rect.right() - w - 6.0, rect.top() + 16.0);
                painter.line_segment([sp - Vec2::new(5.0, 0.0), sp + Vec2::new(5.0, 0.0)], faint);
                painter.line_segment([sp - Vec2::new(0.0, 5.0), sp + Vec2::new(0.0, 5.0)], faint);
            }
            StarterKind::Handoff => {
                let w = (rect.width() * 0.44).min(130.0);
                let cx = rect.right() - w * 0.55 - 12.0;
                let base_y = rect.bottom() - 18.0;
                // stacked pages
                for i in 0..3 {
                    let offset = i as f32 * 4.0;
                    let page = Rect::from_min_size(
                        Pos2::new(cx - w * 0.22 + offset, base_y - 62.0 - offset),
                        Vec2::new(w * 0.34, w * 0.32),
                    );
                    painter.rect_filled(page, CornerRadius::same(3), if i == 2 { paper } else { tint });
                    painter.rect_stroke(page, CornerRadius::same(3), faint, StrokeKind::Inside);
                }
                // box
                let box_rect = Rect::from_min_size(
                    Pos2::new(cx - w * 0.5, base_y - 34.0),
                    Vec2::new(w, 34.0),
                );
                painter.rect_filled(box_rect, CornerRadius::same(4), paper);
                painter.rect_stroke(box_rect, CornerRadius::same(4), stroke, StrokeKind::Inside);
                painter.line_segment(
                    [Pos2::new(box_rect.left(), box_rect.top() + 12.0), Pos2::new(box_rect.right(), box_rect.top() + 12.0)],
                    faint,
                );
                painter.rect_filled(
                    Rect::from_center_size(
                        Pos2::new(box_rect.center().x, box_rect.top() + 12.0),
                        Vec2::new(w * 0.24, 5.0),
                    ),
                    CornerRadius::same(2),
                    tint,
                );
                // delivery arrow path
                for i in 0..7 {
                    let t = i as f32 / 7.0;
                    let p = Pos2::new(
                        rect.right() - 26.0 - t * (w * 0.5),
                        rect.top() + 26.0 + (t * 12.0).sin() * 8.0,
                    );
                    let q = Pos2::new(p.x - 6.0, p.y + 5.0);
                    painter.line_segment([p, q], faint);
                }
                painter.line_segment(
                    [Pos2::new(rect.right() - 26.0, rect.top() + 20.0), Pos2::new(rect.right() - 38.0, rect.top() + 20.0)],
                    faint,
                );
            }
        }
    }

    fn draw_starter_detail(&mut self, ui: &mut Ui, rect: Rect, pal: &Palette, kind: StarterKind) {
        let col_w = 672.0_f32.min((rect.width() - 48.0).max(360.0));
        let x0 = rect.center().x - col_w * 0.5;
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(Rect::from_min_max(
                    Pos2::new(x0, rect.top() + 18.0),
                    Pos2::new(x0 + col_w, rect.bottom() - 8.0),
                ))
                .layout(Layout::top_down(Align::LEFT)),
        );
        child.set_width(col_w);
        let back = ui::icon_text_button(&mut child, pal, Icon::ChevronLeft, "返回", 84.0, 30.0, false, false);
        if back.clicked() {
            self.starter_open = None;
            return;
        }
        child.add_space(12.0);
        let (title, eyebrow, line) = match kind {
            StarterKind::Research => ("研究", "RESEARCH", "从文献综述到论文复现，看完整做完的研究任务"),
            StarterKind::Guides => ("指南", "HOW-TO", "信源检索、模型选择、图像生成怎么用"),
            StarterKind::Handoff => ("接力", "HANDOFF", "在已有项目里继续你之前的任务"),
        };
        child.horizontal(|ui| {
            ui.label(RichText::new(title).font(theme::bold_font(24.0)).color(pal.fg));
            ui.add_space(4.0);
            ui.label(RichText::new(eyebrow).font(theme::font(11.0)).color(pal.muted_fg));
        });
        child.label(RichText::new(line).font(theme::font(14.5)).color(pal.muted_fg));
        child.add_space(14.0);
        ScrollArea::vertical()
            .id_salt(("starter_scroll", title))
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                match kind {
                    StarterKind::Research => {
                        pages::draw_research_examples(self, ui, pal);
                    }
                    StarterKind::Guides => {
                        pages::draw_guides(self, ui, pal);
                    }
                    StarterKind::Handoff => {
                        pages::draw_handoff(self, ui, pal);
                    }
                }
                ui.add_space(24.0);
            });
    }

    fn draw_composer(&mut self, ui: &mut Ui, rect: Rect, pal: &Palette, conv_id: Option<&str>) {
        let col_w = 672.0_f32.min((rect.width() - 32.0).max(300.0));
        let x0 = rect.center().x - col_w * 0.5;
        let has_atts = !self.attachments.is_empty();
        let mut remove_idx: Option<usize> = None;
        if has_atts {
            let att_rect = Rect::from_min_size(
                Pos2::new(x0, rect.top() + 2.0),
                Vec2::new(col_w, 38.0),
            );
            let mut att_ui = ui.new_child(
                UiBuilder::new()
                    .max_rect(att_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            att_ui.spacing_mut().item_spacing.x = 6.0;
            att_ui.set_clip_rect(att_rect);
            ScrollArea::horizontal().id_salt("pending_files").show(&mut att_ui, |ui| {
            ui.horizontal(|att_ui| {
            for (idx, att) in self.attachments.iter().enumerate() {
                let font = theme::font(12.0);
                let name = fit_text(att_ui.painter(), &att.name, font.clone(), 118.0);
                let w = measure_text(att_ui.painter(), &name, font.clone()).x + 54.0;
                let (r, resp) =
                    att_ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::click());
                att_ui.painter().rect_filled(r, CornerRadius::same(10), pal.card);
                att_ui.painter().rect_stroke(
                    r,
                    CornerRadius::same(10),
                    Stroke::new(1.0_f32, pal.border),
                    StrokeKind::Inside,
                );
                let frect = Rect::from_center_size(
                    Pos2::new(r.left() + 17.0, r.center().y),
                    Vec2::splat(14.0),
                );
                icons::paint(
                    att_ui.painter(),
                    frect,
                    if att.content.is_some() { Icon::FileText } else { Icon::Paperclip },
                    pal.muted_fg,
                    1.35,
                );
                att_ui.painter().text(
                    Pos2::new(r.left() + 29.0, r.center().y),
                    Align2::LEFT_CENTER,
                    name,
                    font,
                    pal.fg,
                );
                let x = Rect::from_center_size(
                    Pos2::new(r.right() - 15.0, r.center().y),
                    Vec2::splat(18.0),
                );
                let xresp = att_ui.interact(x, att_ui.id().with(("rm_att", idx)), Sense::click());
                icons::paint(
                    att_ui.painter(),
                    x.shrink(4.5),
                    Icon::X,
                    if xresp.hovered() { pal.danger } else { pal.muted_fg },
                    1.3,
                );
                if xresp.clicked() {
                    remove_idx = Some(idx);
                }
                if resp.on_hover_text(format!("{} · 点击预览和另存为", att.name)).clicked() && !xresp.clicked() {
                    if let Some(text) = &att.content { self.document = Some((att.name.clone(), text.clone())); }
                }
            }
            });
            });
        }
        if let Some(idx) = remove_idx {
            if idx < self.attachments.len() {
                self.attachments.remove(idx);
            }
        }

        let box_top = if has_atts { rect.top() + 44.0 } else { rect.top() + 2.0 };
        let box_bottom = rect.bottom() - 8.0;
        let box_rect = Rect::from_min_max(
            Pos2::new(x0, box_top),
            Pos2::new(x0 + col_w, box_bottom),
        );
        // Shadow + rounded input shell.
        let sh = box_rect.translate(Vec2::new(0.0, 2.0));
        ui.painter().rect_filled(
            sh.expand(2.0),
            CornerRadius::same(25),
            Color32::from_black_alpha(if pal.dark { 40 } else { 10 }),
        );
        ui.painter().rect_filled(box_rect, CornerRadius::same(24), pal.input_bg);
        ui.painter().rect_stroke(
            box_rect,
            CornerRadius::same(24),
            Stroke::new(1.0_f32, pal.border),
            StrokeKind::Inside,
        );

        let input_rect = Rect::from_min_max(
            Pos2::new(box_rect.left() + 16.0, box_rect.top() + 12.0),
            Pos2::new(box_rect.right() - 16.0, box_rect.bottom() - 44.0),
        );
        let text_id = ui.make_persistent_id(("composer_input", conv_id.unwrap_or("new")));
        if self.focus_composer {
            ui.memory_mut(|m| m.request_focus(text_id));
            self.focus_composer = false;
        }
        let focused = ui.memory(|m| m.has_focus(text_id));
        let mut enter_send = false;
        if focused && self.document.is_none() {
            enter_send = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
        }
        let rows = estimate_rows(&self.composer, input_rect.width());
        let desired_rows = rows.clamp(2, 6);
        let mut input_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(input_rect)
                .layout(Layout::top_down(Align::LEFT)),
        );
        let te = egui::TextEdit::multiline(&mut self.composer)
            .id(text_id)
            .frame(false)
            .font(theme::font(14.5))
            .text_color(pal.fg)
            .hint_text(
                RichText::new("拖入材料，输入“生成 Word 报告”或 /任务 加目标…")
                    .font(theme::font(14.5))
                    .color(pal.placeholder),
            )
            .desired_width(input_rect.width())
            .desired_rows(desired_rows)
            .margin(Margin::same(0));
        input_ui.set_clip_rect(input_rect);
        ScrollArea::vertical().id_salt(text_id.with("scroll")).show(&mut input_ui, |ui| { ui.add(te); });
        if input_ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.model_menu_open = false;
        }

        // Toolbar.
        let bar_rect = Rect::from_min_max(
            Pos2::new(box_rect.left() + 8.0, box_rect.bottom() - 42.0),
            Pos2::new(box_rect.right() - 8.0, box_rect.bottom() - 6.0),
        );
        let mut bar = ui.new_child(
            UiBuilder::new()
                .max_rect(bar_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        bar.spacing_mut().item_spacing.x = 2.0;
        let folder_label = match &self.config.workspace {
            Some(p) => Path::new(p)
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| p.clone()),
            None => "工作目录".into(),
        };
        if ui::icon_button(&mut bar, pal, Icon::Folder, 30.0, false)
            .on_hover_text(format!("工作目录：{}（点击选择）", folder_label))
            .clicked()
        {
            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                self.config.workspace = Some(folder.to_string_lossy().to_string());
                self.config.save();
                self.toast("已设置工作目录", false);
            }
        }
        if self.config.workspace.is_some() {
            let shown = fit_text(bar.painter(), &folder_label, theme::font(12.0), 84.0);
            let (r, resp) = bar.allocate_exact_size(
                Vec2::new(measure_text(bar.painter(), &shown, theme::font(12.0)).x + 8.0, 24.0),
                Sense::hover(),
            );
            bar.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                shown,
                theme::font(12.0),
                pal.muted_fg,
            );
            let _ = resp;
        }
        if ui::icon_button(&mut bar, pal, Icon::Paperclip, 30.0, false)
            .on_hover_text("添加 Word (.docx)、Markdown 或文本，发送时会把正文交给所选模型")
            .clicked()
        {
            if let Some(files) = rfd::FileDialog::new().pick_files() {
                for f in files {
                    self.add_file_attachment(&f);
                }
            }
        }

        let mut send_clicked = false;
        let mut stop_clicked = false;
        bar.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let streaming_here = self
                .streaming
                .as_ref()
                .map(|s| Some(s.conv_id.as_str()) == conv_id || conv_id.is_none())
                .unwrap_or(false);
            let can_send = !self.composer.trim().is_empty() && self.streaming.is_none();
            let (send_rect, send_resp) =
                ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
            let hovered = send_resp.hovered();
            if streaming_here {
                ui.painter()
                    .circle_filled(send_rect.center(), 15.0, pal.primary);
                icons::paint(
                    ui.painter(),
                    Rect::from_center_size(send_rect.center(), Vec2::splat(15.0)),
                    Icon::Stop,
                    pal.primary_fg,
                    1.6,
                );
                if send_resp.clicked() {
                    stop_clicked = true;
                }
            } else {
                let fill = if can_send {
                    if hovered {
                        pal.primary.gamma_multiply(0.84)
                    } else {
                        pal.primary
                    }
                } else {
                    pal.muted
                };
                ui.painter().circle_filled(send_rect.center(), 15.0, fill);
                icons::paint(
                    ui.painter(),
                    Rect::from_center_size(send_rect.center(), Vec2::splat(16.0)),
                    Icon::ArrowUp,
                    if can_send { pal.primary_fg } else { pal.placeholder },
                    1.75,
                );
                if send_resp.clicked() && can_send {
                    send_clicked = true;
                }
            }
            if hovered {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let _ = send_resp.on_hover_text(if streaming_here {
                "停止生成"
            } else {
                "发送（Enter）"
            });

            // Context usage ring.
            let (used_tokens, max_tokens) = self.context_usage(conv_id);
            let frac = (used_tokens as f32 / max_tokens.max(1) as f32).clamp(0.0, 1.0);
            let (ring_rect, ring_resp) =
                ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
            ui::draw_ring(
                ui.painter(),
                ring_rect.center(),
                8.0,
                frac,
                pal.border,
                if frac > 0.85 { pal.amber } else { pal.fg },
            );
            let _ = ring_resp.on_hover_text(format!(
                "上下文用量约 {:.1}%（按当前 {} 档位估算，实际由模型决定）",
                frac * 100.0,
                context_label(&self.config.context)
            ));

            // Model chip.
            let label = format!(
                "{} · {} · {}",
                self.config.model(),
                effort_label(&self.config.effort),
                mode_label(&self.config.mode)
            );
            let mut label = label;
            if self.config.context != "256k" {
                label.push_str(&format!(" · {}", context_label(&self.config.context)));
            }
            let font = theme::font(12.5);
            let shown = fit_text(ui.painter(), &label, font.clone(), 175.0);
            let chip_w = (measure_text(ui.painter(), &shown, font.clone()).x + 40.0).min(220.0);
            let (chip_rect, chip_resp) =
                ui.allocate_exact_size(Vec2::new(chip_w, 28.0), Sense::click());
            let ch_hover = chip_resp.hovered() || self.model_menu_open;
            if ch_hover {
                ui.painter()
                    .rect_filled(chip_rect, CornerRadius::same(8), pal.hover);
            }
            icons::paint(
                ui.painter(),
                Rect::from_center_size(
                    Pos2::new(chip_rect.left() + 14.0, chip_rect.center().y),
                    Vec2::splat(15.0),
                ),
                Icon::Cube,
                pal.muted_fg,
                1.45,
            );
            ui.painter().text(
                Pos2::new(chip_rect.left() + 27.0, chip_rect.center().y),
                Align2::LEFT_CENTER,
                shown,
                font,
                if ch_hover { pal.fg } else { pal.muted_fg },
            );
            if chip_resp.clicked() {
                self.model_menu_open = !self.model_menu_open;
                self.model_menu_frame = ui.ctx().cumulative_pass_nr();
                self.model_menu_pos = Pos2::new(chip_rect.left(), chip_rect.top() - 8.0);
                self.model_chip_rect = chip_rect;
                self.model_search.clear();
            }
            if chip_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
        });

        if enter_send {
            send_clicked = true;
        }
        if stop_clicked {
            self.stop_streaming();
            self.store.save_conversations();
        }
        if send_clicked {
            let ctx = ui.ctx().clone();
            self.send_message(&ctx, conv_id);
        }
    }

    fn context_usage(&self, conv_id: Option<&str>) -> (usize, usize) {
        let max_tokens = self.config.context_tokens();
        let attachment_bytes = |files: &[Attachment]| files.iter().filter_map(|a| a.content.as_ref()).map(String::len).sum::<usize>();
        let mut bytes = self.composer.len() + attachment_bytes(&self.attachments);
        if let Some(id) = conv_id {
            if let Some(conv) = self.store.conversation(id) {
                for m in &conv.messages {
                    bytes += m.content.len() + attachment_bytes(&m.attachments);
                }
            }
        }
        (bytes / 3, max_tokens)
    }

    fn draw_chat(&mut self, ui: &mut Ui, rect: Rect, pal: &Palette, conv_id: &str) {
        let Some(conv) = self.store.conversation(conv_id).cloned() else {
            return;
        };
        let mut body_rect = rect;
        if self.info_panel_open && rect.width() > 720.0 {
            let panel_w = 256.0;
            let panel_rect = Rect::from_min_max(
                Pos2::new(rect.right() - panel_w, rect.top()),
                rect.max,
            );
            body_rect.max.x = panel_rect.left();
            ui.painter().line_segment(
                [
                    Pos2::new(panel_rect.left(), panel_rect.top() + 6.0),
                    Pos2::new(panel_rect.left(), panel_rect.bottom() - 6.0),
                ],
                Stroke::new(1.0_f32, pal.border),
            );
            let mut info_ui = ui.new_child(
                UiBuilder::new()
                    .max_rect(panel_rect.shrink2(Vec2::new(14.0, 12.0)))
                    .layout(Layout::top_down(Align::LEFT)),
            );
            pages::draw_info_panel(self, &mut info_ui, pal, &conv);
        }

        let reserved = if self.attachments.is_empty() { 114.0 } else { 154.0 };
        let composer_rect = Rect::from_min_max(
            Pos2::new(body_rect.left(), body_rect.bottom() - reserved),
            body_rect.max,
        );
        let messages_rect = Rect::from_min_max(
            body_rect.min,
            Pos2::new(body_rect.right(), composer_rect.top()),
        );
        // Message stream.
        let mut scroll_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(messages_rect)
                .layout(Layout::top_down(Align::LEFT)),
        );
        scroll_ui.set_clip_rect(messages_rect);
        let streaming_msg_id = self
            .streaming
            .as_ref()
            .filter(|s| s.conv_id == conv_id)
            .map(|s| s.msg_id.clone());
        let mut retry: Option<String> = None;
        let mut open_settings_for_error = false;
        let mut expanded_toggle: Option<String> = None;
        let mut copy_text: Option<String> = None;
        ScrollArea::vertical()
            .id_salt(("chat_scroll", conv_id))
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(&mut scroll_ui, |ui| {
                let col_w = 672.0_f32.min((messages_rect.width() - 32.0).max(240.0));
                let pad_x = ((messages_rect.width() - col_w) * 0.5).max(16.0);
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.add_space(pad_x);
                    ui.vertical(|ui| {
                        ui.set_width(col_w);
                        ui.spacing_mut().item_spacing.y = 16.0;
                        let total = conv.messages.len();
                        for (idx, msg) in conv.messages.iter().enumerate() {
                            let is_last = idx + 1 == total;
                            if msg.role == "user" {
                                draw_user_message(ui, pal, msg);
                            } else {
                                let streaming = streaming_msg_id.as_deref() == Some(msg.id.as_str());
                                let reasoning_open =
                                    self.expanded_reasoning.contains(&msg.id) || streaming;
                                draw_assistant_message(
                                    ui,
                                    pal,
                                    msg,
                                    streaming,
                                    reasoning_open,
                                    is_last && msg.error.is_some(),
                                    &mut retry,
                                    &mut expanded_toggle,
                                    &mut copy_text,
                                    &mut self.document,
                                    &mut open_settings_for_error,
                                );
                            }
                        }
                        ui.add_space(8.0);
                    });
                });
            });
        if let Some(id) = expanded_toggle {
            if !self.expanded_reasoning.remove(&id) {
                self.expanded_reasoning.insert(id);
            }
        }
        if let Some(text) = copy_text {
            ui.ctx().copy_text(text);
            self.toast("已复制到剪贴板", false);
        }
        if open_settings_for_error {
            self.open_settings(SettingsTab::Models);
        }
        if let Some(id) = retry {
            if self.store.conversation(conv_id).is_some_and(|c| c.messages.iter().any(|m| m.id == id && m.task.is_some())) {
                self.run_task(conv_id, &id);
            } else { self.retry_last(conv_id); }
        }
        // Composer at bottom.
        self.draw_composer(ui, composer_rect, pal, Some(conv_id));
    }

    fn draw_model_menu(&mut self, ui: &mut Ui, pal: &Palette) {
        if !self.model_menu_open {
            return;
        }
        let frame = ui.ctx().cumulative_pass_nr();
        if frame == self.model_menu_frame {
            return;
        }
        let screen = ui.ctx().screen_rect();
        let w = 316.0;
        let mut x = self.model_menu_pos.x.clamp(screen.left() + 8.0, screen.right() - w - 8.0);
        let models = self.config.models.clone();
        let list_rows = models.len().min(7) as f32 * 32.0;
        let estimated_h = 204.0 + list_rows + if models.len() > 8 { 34.0 } else { 0.0 };
        let y = if self.model_menu_pos.y - estimated_h > screen.top() + 8.0 {
            self.model_menu_pos.y - estimated_h
        } else {
            (self.model_chip_rect.bottom() + 8.0).min(screen.bottom() - estimated_h - 8.0)
        };
        if x < screen.left() + 8.0 {
            x = screen.left() + 8.0;
        }
        let rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, estimated_h));
        egui::Area::new(egui::Id::new("model_menu_area"))
            .order(egui::Order::Foreground)
            .fixed_pos(rect.min)
            .show(ui.ctx(), |ui| {
                let area_rect = Rect::from_min_size(rect.min, rect.size());
                ui.painter().rect_filled(
                    area_rect.translate(Vec2::new(0.0, 4.0)).expand(2.0),
                    CornerRadius::same(16),
                    Color32::from_black_alpha(if pal.dark { 80 } else { 22 }),
                );
                ui.painter().rect_filled(area_rect, CornerRadius::same(14), pal.card);
                ui.painter().rect_stroke(
                    area_rect,
                    CornerRadius::same(14),
                    Stroke::new(1.0_f32, pal.border),
                    StrokeKind::Inside,
                );
                let inner = area_rect.shrink2(Vec2::new(10.0, 10.0));
                let mut menu_ui = ui.new_child(
                    UiBuilder::new()
                        .max_rect(inner)
                        .layout(Layout::top_down(Align::LEFT)),
                );
                menu_ui.set_width(inner.width());
                menu_ui.spacing_mut().item_spacing.y = 2.0;
                menu_ui.label(
                    RichText::new("模型")
                        .font(theme::font(11.5))
                        .color(pal.muted_fg),
                );
                if models.len() > 8 {
                    ui::text_field(
                        &mut menu_ui,
                        pal,
                        &mut self.model_search,
                        "搜索模型",
                        inner.width(),
                        28.0,
                        false,
                        false,
                        "model_search",
                    );
                    menu_ui.add_space(2.0);
                }
                let query = self.model_search.trim().to_lowercase();
                let filtered: Vec<String> = models
                    .iter()
                    .filter(|m| query.is_empty() || m.to_lowercase().contains(&query))
                    .cloned()
                    .collect();
                if filtered.is_empty() {
                    menu_ui.label(
                        RichText::new("还没有配置模型，请打开设置添加")
                            .font(theme::font(12.5))
                            .color(pal.muted_fg),
                    );
                    if ui::subtle_button(&mut menu_ui, pal, "打开设置", inner.width(), 30.0, true)
                        .clicked()
                    {
                        self.model_menu_open = false;
                        self.open_settings(SettingsTab::Models);
                    }
                } else {
                    ScrollArea::vertical()
                        .id_salt("model_menu_list")
                        .max_height(list_rows.max(36.0))
                        .auto_shrink([false, false])
                        .show(&mut menu_ui, |ui| {
                            for m in &filtered {
                                let active = m == self.config.model();
                                let (r, resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 30.0),
                                    Sense::click(),
                                );
                                if active || resp.hovered() {
                                    ui.painter().rect_filled(
                                        r,
                                        CornerRadius::same(7),
                                        if active { pal.selected } else { pal.hover },
                                    );
                                }
                                icons::paint(
                                    ui.painter(),
                                    Rect::from_center_size(
                                        Pos2::new(r.left() + 15.0, r.center().y),
                                        Vec2::splat(14.0),
                                    ),
                                    Icon::Cube,
                                    pal.muted_fg,
                                    1.35,
                                );
                                let name = fit_text(
                                    ui.painter(),
                                    m,
                                    theme::font(13.0),
                                    r.width() - 46.0,
                                );
                                ui.painter().text(
                                    Pos2::new(r.left() + 27.0, r.center().y),
                                    Align2::LEFT_CENTER,
                                    name,
                                    theme::font(13.0),
                                    pal.fg,
                                );
                                if active {
                                    icons::paint(
                                        ui.painter(),
                                        Rect::from_center_size(
                                            Pos2::new(r.right() - 14.0, r.center().y),
                                            Vec2::splat(13.0),
                                        ),
                                        Icon::Check,
                                        pal.fg,
                                        1.5,
                                    );
                                }
                                if resp.clicked() {
                                    self.config.default_model = m.clone();
                                    self.config.provider = if self.config.provider.is_empty() {
                                        "custom".into()
                                    } else {
                                        self.config.provider.clone()
                                    };
                                    self.config.save();
                                    self.model_menu_open = false;
                                }
                            }
                        });
                }
                menu_ui.add_space(4.0);
                ui::divider(&mut menu_ui, pal);
                menu_ui.add_space(2.0);
                menu_ui.label(
                    RichText::new("推理强度")
                        .font(theme::font(11.5))
                        .color(pal.muted_fg),
                );
                menu_ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for id in effort_ids() {
                        let active = self.config.effort == id;
                        if ui::pill_button(ui, pal, effort_label(id), active, 26.0).clicked() {
                            self.config.effort = id.into();
                            self.config.save();
                        }
                    }
                });
                menu_ui.add_space(2.0);
                menu_ui.label(
                    RichText::new("模式")
                        .font(theme::font(11.5))
                        .color(pal.muted_fg),
                );
                menu_ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for id in mode_ids() {
                        let active = self.config.mode == id;
                        let resp = ui::pill_button(ui, pal, mode_label(id), active, 26.0);
                        let resp = resp.on_hover_text(mode_description(id));
                        if resp.clicked() {
                            self.config.mode = id.into();
                            self.config.save();
                        }
                    }
                });
                menu_ui.add_space(2.0);
                menu_ui.label(
                    RichText::new("上下文档位（用于预算估算）")
                        .font(theme::font(11.5))
                        .color(pal.muted_fg),
                );
                menu_ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for id in context_ids() {
                        let active = self.config.context == id;
                        if ui::pill_button(ui, pal, context_label(id), active, 26.0).clicked() {
                            self.config.context = id.into();
                            self.config.save();
                        }
                    }
                });
            });
        // Close when clicking outside.
        let clicked_outside = ui.input(|i| {
            i.pointer.any_click()
                && i.pointer
                    .interact_pos()
                    .map(|p| !rect.contains(p) && !self.model_chip_rect.contains(p))
                    .unwrap_or(false)
        });
        if clicked_outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.model_menu_open = false;
        }
    }

    fn draw_toast(&mut self, ui: &mut Ui, pal: &Palette, time: f64) {
        let Some((text, until, error)) = self.toast.clone() else {
            return;
        };
        if time > until {
            self.toast = None;
            return;
        }
        let screen = ui.ctx().screen_rect();
        let font = theme::font(13.0);
        let max_w = (screen.width() - 80.0).min(560.0);
        let galley = ui
            .painter()
            .layout(text.clone(), font, pal.fg, max_w);
        let size = galley.size();
        let w = size.x + 42.0;
        let h = size.y + 20.0;
        let rect = Rect::from_center_size(
            Pos2::new(screen.center().x, screen.bottom() - h * 0.5 - 24.0),
            Vec2::new(w, h),
        );
        ui.painter().rect_filled(
            rect.translate(Vec2::new(0.0, 3.0)).expand(1.0),
            CornerRadius::same(12),
            Color32::from_black_alpha(if pal.dark { 80 } else { 28 }),
        );
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(12),
            if pal.dark {
                Color32::from_rgb(0x26, 0x26, 0x26)
            } else {
                Color32::from_rgb(0x17, 0x17, 0x17)
            },
        );
        let fg = Color32::from_rgb(0xFA, 0xFA, 0xFA);
        let icon_rect = Rect::from_center_size(
            Pos2::new(rect.left() + 20.0, rect.center().y),
            Vec2::splat(15.0),
        );
        icons::paint(
            ui.painter(),
            icon_rect,
            if error { Icon::Alert } else { Icon::Check },
            if error { Color32::from_rgb(0xFB, 0xBF, 0x24) } else { Color32::from_rgb(0x4A, 0xDE, 0x80) },
            1.6,
        );
        ui.painter().galley(
            Pos2::new(rect.left() + 32.0, rect.center().y - size.y * 0.5),
            galley,
            fg,
        );
        let _ = palette_fg(pal);
    }

    fn draw_confirm_delete(&mut self, ui: &mut Ui, pal: &Palette) {
        let Some(id) = self.confirm_delete.clone() else {
            return;
        };
        let screen = ui.ctx().screen_rect();
        ui.painter()
            .rect_filled(screen, CornerRadius::ZERO, pal.overlay);
        let w = 380.0;
        let h = 168.0;
        let rect = Rect::from_center_size(screen.center(), Vec2::new(w, h));
        ui::shadow_rect(ui.painter(), rect, 18, pal.card, pal.border, pal.shadow);
        ui.painter().text(
            Pos2::new(rect.left() + 24.0, rect.top() + 26.0),
            Align2::LEFT_TOP,
            "删除这个任务？",
            theme::bold_font(17.0),
            pal.fg,
        );
        ui.painter().text(
            Pos2::new(rect.left() + 24.0, rect.top() + 60.0),
            Align2::LEFT_TOP,
            "任务和聊天记录会从本机删除，无法恢复。",
            theme::font(13.0),
            pal.muted_fg,
        );
        let delete_rect =
            Rect::from_min_size(Pos2::new(rect.right() - 194.0, rect.bottom() - 48.0), Vec2::new(84.0, 32.0));
        let cancel_rect =
            Rect::from_min_size(Pos2::new(rect.right() - 286.0, rect.bottom() - 48.0), Vec2::new(84.0, 32.0));
        let mut do_delete = false;
        let mut do_cancel = false;
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(Rect::from_min_size(cancel_rect.min, Vec2::new(270.0, 32.0)))
                .layout(Layout::left_to_right(Align::Center)),
        );
        child.spacing_mut().item_spacing.x = 8.0;
        if ui::subtle_button(&mut child, pal, "取消", 84.0, 32.0, true).clicked() {
            do_cancel = true;
        }
        if ui::solid_button(&mut child, pal, "删除", 84.0, 32.0, true).clicked() {
            do_delete = true;
        }
        let _ = delete_rect;
        if do_delete {
            if self.streaming.as_ref().is_some_and(|s| s.conv_id == id) {
                self.stop_streaming();
            }
            self.drafts.remove(&id);
            self.store.delete_conversation(&id);
            self.store.save_conversations();
            if self.current_conv_id() == Some(id.as_str()) {
                self.page = Page::Home;
                self.load_draft_for(&Page::Home);
            }
            self.confirm_delete = None;
        } else if do_cancel
            || ui.input(|i| i.pointer.any_click() && !rect.contains(i.pointer.interact_pos().unwrap_or(Pos2::ZERO)))
        {
            self.confirm_delete = None;
        }
    }

    fn draw_confirm_clear(&mut self, ui: &mut Ui, pal: &Palette) {
        if !self.confirm_clear {
            return;
        }
        let screen = ui.ctx().screen_rect();
        ui.painter()
            .rect_filled(screen, CornerRadius::ZERO, pal.overlay);
        let w = 400.0;
        let h = 176.0;
        let rect = Rect::from_center_size(screen.center(), Vec2::new(w, h));
        ui::shadow_rect(ui.painter(), rect, 18, pal.card, pal.border, pal.shadow);
        ui.painter().text(
            Pos2::new(rect.left() + 24.0, rect.top() + 26.0),
            Align2::LEFT_TOP,
            "清空全部任务？",
            theme::bold_font(17.0),
            pal.fg,
        );
        ui.painter().text(
            Pos2::new(rect.left() + 24.0, rect.top() + 60.0),
            Align2::LEFT_TOP,
            "所有本地聊天记录会被删除，设置和已生成图片不受影响。",
            theme::font(13.0),
            pal.muted_fg,
        );
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(Rect::from_min_size(
                    Pos2::new(rect.right() - 204.0, rect.bottom() - 48.0),
                    Vec2::new(180.0, 32.0),
                ))
                .layout(Layout::left_to_right(Align::Center)),
        );
        child.spacing_mut().item_spacing.x = 8.0;
        let mut clear = false;
        let mut cancel = false;
        if ui::subtle_button(&mut child, pal, "取消", 84.0, 32.0, true).clicked() {
            cancel = true;
        }
        if ui::solid_button(&mut child, pal, "清空", 84.0, 32.0, true).clicked() {
            clear = true;
        }
        if clear {
            self.stop_streaming();
            self.attachments.clear();
            self.store.conversations.clear();
            self.store.save_conversations();
            self.drafts.clear();
            self.composer.clear();
            self.page = Page::Home;
            self.confirm_clear = false;
            self.toast("已清空全部任务", false);
        } else if cancel
            || ui.input(|i| i.pointer.any_click() && !rect.contains(i.pointer.interact_pos().unwrap_or(Pos2::ZERO)))
        {
            self.confirm_clear = false;
        }
    }
}

#[cfg(test)]
mod interaction_tests {
    use super::*;

    fn app() -> OpenLabApp {
        OpenLabApp::from_parts(Default::default(), Default::default(), Default::default(), None)
    }

    #[test]
    fn task_survives_process_restart_and_reconciles_file() {
        use std::process::Command;
        let Ok(phase) = std::env::var("OPENLAB_QA_PHASE") else {
            let dir = tempfile::tempdir().unwrap();
            let (base, server) = crate::harness::tests::restart_server();
            let run = |phase: &str| {
                let result = Command::new(std::env::current_exe().unwrap())
                    .args(["--exact", "app::interaction_tests::task_survives_process_restart_and_reconciles_file"])
                    .env("OPENLAB_QA_PHASE", phase).env("OPENLAB_DATA_DIR", dir.path())
                    .env("OPENLAB_BASE_URL", &base).env("OPENLAB_MODEL", "fixture")
                    .env("OPENLAB_API_KEY", "").env("OPENLAB_INTRANET_ONLY", "1").status().unwrap();
                assert!(result.success(), "{phase}");
            };
            run("pause");
            run("write");
            assert_eq!(server.join().unwrap().len(), 4); // Service gone before final restart.
            let path = dir.path().join("result.docx");
            let modified = || std::fs::metadata(&path).unwrap().modified().unwrap();
            let timestamp = modified();
            run("verify");
            assert_eq!(timestamp, modified());
            return;
        };
        let ctx = egui::Context::default();
        let mut app = OpenLabApp::from_parts(ctx.clone(), config::Config::load(), Store::load(), None);
        let dir = config::data_dir();
        let output = dir.join("result.docx");
        if phase == "pause" {
            assert!(app.store.conversations.is_empty());
            crate::harness::memory_command(&app.config, "/记住 简短").unwrap().unwrap();
            let path = dir.join("chosen.txt");
            crate::documents::save(&path, "首批12个站点已试用，另有3个计划试用。" ).unwrap();
            app.add_file_attachment(&path);
            assert_eq!(app.attachments.len(), 1);
            let user = Message::user("生成 Word。只写两节：进展、下一步。", app.attachments.clone());
            app.start_task(user, None, Some(output));
            assert!(app.streaming.is_some());
            app.stop_streaming();
            assert!(Store::load().conversations[0].has_attention());
            return;
        }
        assert_eq!(crate::harness::notes(&app.config).unwrap(), ["简短"]);
        let conv = &app.store.conversations[0];
        assert!(conv.has_attention());
        assert!(app.build_chat_job(conv, "new").history.is_empty());
        let cid = conv.id.clone();
        let mid = conv.messages[1].id.clone();
        app.run_task(&cid, &mid);
        let deadline = std::time::Instant::now() + Duration::from_secs(15);
        while app.streaming.is_some() {
            assert!(std::time::Instant::now() < deadline);
            let event = app.rx.recv_timeout(Duration::from_secs(8)).unwrap();
            if phase == "write" && output.exists() {
                // Leave disk at the last acknowledged checkpoint, before verification.
                assert!(matches!(event, BgEvent::TaskUpdate { state: Some(_), .. }));
                assert!(Store::load().conversations[0].has_attention());
                return;
            }
            app.tx.send(event).unwrap();
            app.poll_events(&ctx);
        }
        let saved = Store::load();
        let msg = &saved.conversations[0].messages[1];
        assert_eq!(msg.error, None);
        assert_eq!(phase, "verify");
        assert_eq!(msg.task.as_ref().unwrap().artifact(), Some(output.as_path()));
        assert!(!saved.conversations[0].has_attention());
    }

    #[test]
    fn long_messages_stay_in_column() {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        let pal = theme::palette(ThemeMode::Light);
        for prefix in ["用户", "- ", "> ", "1. ", ""] {
            let text = format!("{prefix}{}末尾", "连续的中文与ABC".repeat(20));
            // CentralPanel fills its viewport. Use the intended 360 px column plus 8 px margins,
            // not egui's 10,000 px headless default, which cannot be shrunk with set_width.
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(376., 800.))), ..Default::default() };
            let out = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.set_width(360.);
                    if prefix == "用户" {
                        draw_user_message(ui, &pal, &Message::user(text.clone(), vec![]));
                    } else { markdown::show(ui, &text, &pal, false); }
                });
            });
            let t = out.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text().ends_with("末尾") => Some(t), _ => None
            }).expect("缺少末尾");
            assert!(t.pos.x >= 7. && t.pos.x + t.galley.size().x <= 369. && !t.galley.elided, "{prefix}: {:?} {:?}", t.pos, t.galley.size());
        }
    }

    #[test]
    fn render_pages_and_settings_at_two_sizes() {
        let mut a = app();
        let ctx = a.ctx.clone();
        theme::install_fonts(&ctx);
        let mut c = Conversation::new("中文测试", "mock");
        let chat = Page::Chat(c.id.clone());
        c.messages.push(Message::user("问题", vec![]));
        let mut reply = Message::assistant();
        reply.content = "# 测试\n**你好**\n```rust\nfn main() {}\n```".into();
        c.messages.push(reply);
        a.store.insert_conversation(c);
        for (width, mode) in [(1280., ThemeMode::Light), (800., ThemeMode::Dark)] {
            a.config.theme = mode;
            theme::apply_theme(&ctx, mode);
            let pal = theme::palette(mode);
            for page in [Page::Home, chat.clone(), Page::Images, Page::Hosts, Page::Skills, Page::Team, Page::Lab] {
                a.navigate(page);
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 680.))), ..Default::default() };
                let frame = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let rect = ui.max_rect();
                        a.draw_sidebar(ui, rect, &pal);
                        a.draw_main(ui, rect, &pal);
                    });
                });
                assert!(!frame.shapes.is_empty());
            }
            for tab in [SettingsTab::Models, SettingsTab::Appearance, SettingsTab::Data, SettingsTab::About] {
                a.open_settings(tab);
                let frame = ctx.run(Default::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| pages::draw_settings(&mut a, ctx, ui, &pal));
                });
                assert!(!frame.shapes.is_empty());
            }
        }
    }

    #[test]
    fn switch_chat_restores_text_and_attachment() {
        let mut a = app();
        a.composer = "首页草稿".into();
        a.attachments.push(Attachment { name: "测试.txt".into(), ..Default::default() });
        a.navigate(Page::Chat("other".into()));
        assert!(a.attachments.is_empty() && a.composer.is_empty());
        a.composer = "另一个问题".into();
        a.navigate(Page::Home);
        assert_eq!(a.composer, "首页草稿");
        assert_eq!(a.attachments.len(), 1);
        assert_eq!(a.attachments[0].name, "测试.txt");
    }

    #[test]
    fn stop_unlocks_immediately_and_ignores_late_text() {
        let mut a = app();
        let mut c = Conversation::new("测试", "mock");
        let mut m = Message::assistant();
        m.content = "已收到".into();
        let cancel = Arc::new(AtomicBool::new(false));
        a.streaming = Some(StreamState { conv_id: c.id.clone(), msg_id: m.id.clone(), cancel: cancel.clone() });
        let late = BgEvent::ChatDelta { conv_id: c.id.clone(), msg_id: m.id.clone(), reasoning: false, text: "迟到".into() };
        c.messages.push(m);
        a.store.insert_conversation(c);
        a.stop_streaming();
        assert!(cancel.load(Ordering::Relaxed));
        assert!(a.streaming.is_none());
        a.tx.send(late).unwrap();
        a.poll_events(&a.ctx.clone());
        let text = &a.store.conversations[0].messages[0].content;
        assert!(text.starts_with("已收到") && !text.contains("迟到"));
    }
}

fn palette_fg(pal: &Palette) -> Color32 {
    pal.fg
}

fn estimate_rows(text: &str, width: f32) -> usize {
    let chars_per_line = (width / 8.2).max(20.0);
    let mut rows = 0usize;
    for line in text.split('\n') {
        let count = line.chars().count() as f32;
        rows += ((count / chars_per_line).ceil() as usize).max(1);
    }
    if rows == 0 {
        2
    } else {
        rows + 1
    }
}

fn draw_user_message(ui: &mut Ui, pal: &Palette, msg: &Message) {
    let width = (ui.available_width() - 28.0).clamp(80.0, 520.0);
    ui.with_layout(Layout::top_down(Align::RIGHT), |ui| {
        Frame::new()
            .fill(pal.user_bubble)
            .corner_radius(CornerRadius::same(18))
            .inner_margin(Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.set_max_width(width);
                if !msg.content.trim().is_empty() {
                    let job = {
                        let mut job = egui::text::LayoutJob::default();
                        job.wrap.max_width = width;
                        job.append(
                            &msg.content,
                            0.0,
                            egui::TextFormat {
                                font_id: theme::font(14.5),
                                color: pal.fg,
                                ..Default::default()
                            },
                        );
                        job
                    };
                    ui.add(egui::Label::new(job).halign(Align::LEFT).wrap().selectable(true));
                }
                if !msg.attachments.is_empty() {
                    ui.add_space(4.0);
                    for att in &msg.attachments {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                            icons::paint(
                                ui.painter(),
                                r,
                                if att.content.is_some() {
                                    Icon::FileText
                                } else {
                                    Icon::Paperclip
                                },
                                pal.muted_fg,
                                1.3,
                            );
                            ui.add(egui::Label::new(
                                RichText::new(&att.name)
                                    .font(theme::font(12.0))
                                    .color(pal.muted_fg),
                            ).wrap());
                        });
                    }
                }
            });
    });
}

#[allow(clippy::too_many_arguments)]
fn draw_assistant_message(
    ui: &mut Ui,
    pal: &Palette,
    msg: &Message,
    streaming: bool,
    reasoning_open: bool,
    is_last_error: bool,
    retry: &mut Option<String>,
    expanded_toggle: &mut Option<String>,
    copy_text: &mut Option<String>,
    document: &mut Option<(String, String)>,
    open_settings: &mut bool,
) {
    ui.horizontal_top(|ui| {
        let (avatar, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
        ui.painter()
            .rect_filled(avatar, CornerRadius::same(8), pal.primary);
        icons::paint(
            ui.painter(),
            avatar.shrink(6.0),
            Icon::Spark,
            pal.primary_fg,
            1.35,
        );
        ui.add_space(2.0);
        let col_w = (ui.available_width() - 4.0).max(180.0);
        ui.vertical(|ui| {
            ui.set_width(col_w);
            if let Some(reasoning) = &msg.reasoning {
                if !reasoning.trim().is_empty() {
                    ui.horizontal(|ui| {
                        let label = if streaming && msg.content.trim().is_empty() {
                            "正在思考…"
                        } else {
                            "思考过程"
                        };
                        let font = theme::font(12.5);
                        let w = measure_text(ui.painter(), label, font.clone()).x + 28.0;
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::click());
                        if resp.hovered() {
                            ui.painter()
                                .rect_filled(rect, CornerRadius::same(6), pal.hover);
                        }
                        icons::paint(
                            ui.painter(),
                            Rect::from_center_size(
                                Pos2::new(rect.left() + 12.0, rect.center().y),
                                Vec2::splat(12.0),
                            ),
                            if reasoning_open {
                                Icon::ChevronDown
                            } else {
                                Icon::ChevronRight
                            },
                            pal.muted_fg,
                            1.4,
                        );
                        ui.painter().text(
                            Pos2::new(rect.left() + 22.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            label,
                            font,
                            pal.muted_fg,
                        );
                        if resp.clicked() {
                            *expanded_toggle = Some(msg.id.clone());
                        }
                    });
                    if reasoning_open {
                        Frame::new()
                            .fill(pal.card_alt)
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.set_width((col_w - 26.0).max(120.0));
                                markdown::show(ui, reasoning, pal, false);
                            });
                    }
                }
            }
            if !msg.content.trim().is_empty() {
                if msg.reasoning.as_deref().map(|r| !r.trim().is_empty()).unwrap_or(false) {
                    ui.add_space(4.0);
                }
                markdown::show(ui, &msg.content, pal, streaming);
            } else if streaming {
                markdown::show(ui, "", pal, true);
            }
            if let Some(task) = &msg.task {
                ui.push_id(&msg.id, |ui| {
                    if !task.trace.is_empty() {
                        ui.collapsing("执行记录", |ui| { for entry in &task.trace { ui.label(entry); } });
                    }
                    if let Some(path) = task.artifact() {
                        let err_id = ui.id().with("open_error");
                        if ui.button(format!("打开 Word 附件 · {}", path.file_name().unwrap_or_default().to_string_lossy())).on_hover_text(path.display().to_string()).clicked() {
                            ui.data_mut(|d|d.remove::<String>(err_id));
                            if let Err(e) = task.open() { ui.data_mut(|d|d.insert_temp(err_id, e)); }
                        }
                        if let Some(message) = ui.data(|d|d.get_temp::<String>(err_id)) { ui.colored_label(pal.amber, message); }
                    } else if !streaming && !task.done() {
                        if ui.button("从检查点继续").clicked() { *retry = Some(msg.id.clone()); }
                        if let Some(draft) = task.draft() {
                            if ui.button("查看未验证草稿").clicked() { *document = Some(("未验证草稿".into(), draft)); }
                        }
                    }
                });
            }
            if let Some(err) = &msg.error {
                ui.add_space(4.0);
                Frame::new()
                    .fill(pal.amber_bg)
                    .stroke(Stroke::new(1.0_f32, pal.amber.gamma_multiply(0.35)))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::symmetric(12, 9))
                    .show(ui, |ui| {
                        ui.set_width((col_w - 26.0).max(160.0));
                        ui.horizontal_top(|ui| {
                            let (ic, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                            icons::paint(ui.painter(), ic, Icon::Alert, pal.amber, 1.45);
                            ui.add_space(2.0);
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(err)
                                        .font(theme::font(13.0))
                                        .color(pal.amber),
                                );
                                ui.add_space(2.0);
                                ui.horizontal(|ui| {
                                    if is_last_error && msg.task.is_none() {
                                        if ui::pill_button(ui, pal, "重试", false, 26.0).clicked() {
                                            *retry = Some(msg.id.clone());
                                        }
                                    }
                                    if err.contains("API Key")
                                        || err.contains("HTTP")
                                        || err.contains("连接")
                                        || err.contains("Base URL")
                                        || err.contains("模型")
                                    {
                                        if ui::pill_button(ui, pal, "打开设置", false, 26.0).clicked() {
                                            *open_settings = true;
                                        }
                                    }
                                });
                            });
                        });
                    });
            }
            if !streaming && (!msg.content.trim().is_empty() || msg.error.is_some()) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.label(
                        RichText::new(format_relative(msg.created_at))
                            .font(theme::font(11.0))
                            .color(pal.muted_fg),
                    );
                    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                    if resp.hovered() {
                        ui.painter()
                            .rect_filled(rect, CornerRadius::same(6), pal.hover);
                    }
                    icons::paint(
                        ui.painter(),
                        rect.shrink(5.5),
                        Icon::Copy,
                        if resp.hovered() { pal.fg } else { pal.muted_fg },
                        1.3,
                    );
                    if resp.clicked() {
                        *copy_text = Some(msg.content.clone());
                    }
                    if !msg.content.is_empty() && ui::pill_button(ui, pal, "编辑并另存为", false, 26.).clicked() {
                        *document = Some(("助手回复".into(), msg.content.clone()));
                    }
                });
            }
        });
    });
}
