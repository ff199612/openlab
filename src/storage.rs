use crate::config::{conversations_file, images_dir, images_index_file};
#[cfg(test)]
use crate::config::data_dir;
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static ID_COUNTER: AtomicU64 = AtomicU64::new(1);

pub fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn now_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

pub fn new_id(prefix: &str) -> String {
    let n = ID_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}_{:x}_{:x}", now_millis(), n)
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Attachment {
    pub name: String,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub size: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<std::path::PathBuf>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Message {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<crate::harness::State>,
    /// user | assistant
    pub role: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub reasoning: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    #[serde(default)]
    pub created_at: i64,
}

impl Message {
    pub fn user(content: impl Into<String>, attachments: Vec<Attachment>) -> Self {
        Self {
            id: new_id("msg"),
            task: None,
            role: "user".into(),
            content: content.into(),
            reasoning: None,
            error: None,
            attachments,
            created_at: now_secs(),
        }
    }

    pub fn assistant() -> Self {
        Self {
            id: new_id("msg"),
            task: None,
            role: "assistant".into(),
            content: String::new(),
            reasoning: None,
            error: None,
            attachments: Vec::new(),
            created_at: now_secs(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Conversation {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub messages: Vec<Message>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub updated_at: i64,
}

impl Conversation {
    pub fn new(title: impl Into<String>, model: impl Into<String>) -> Self {
        let now = now_secs();
        Self {
            id: new_id("conv"),
            title: title.into(),
            model: model.into(),
            messages: Vec::new(),
            created_at: now,
            updated_at: now,
        }
    }

    pub fn clean_title(prompt: &str) -> String {
        let line = prompt
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("新任务");
        let mut out: String = line.chars().take(28).collect();
        if line.chars().count() > 28 {
            out.push('…');
        }
        if out.is_empty() {
            "新任务".into()
        } else {
            out
        }
    }

    pub fn has_attention(&self) -> bool {
        self.messages.iter().any(|m| m.task.as_ref().is_some_and(|s| !s.done())) ||
            self.messages.iter().rev().find(|m| m.role == "assistant").is_some_and(|m| m.error.is_some())
    }

    pub fn last_user_prompt(&self) -> Option<&str> {
        self.messages
            .iter()
            .rev()
            .find(|m| m.role == "user")
            .map(|m| m.content.as_str())
    }

    #[allow(dead_code)]
    pub fn message_count(&self) -> usize {
        self.messages.len()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct ImageRecord {
    pub id: String,
    pub file: String,
    pub prompt: String,
    pub model: String,
    pub size: String,
    pub created_at: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Store {
    #[serde(default)]
    pub conversations: Vec<Conversation>,
    #[serde(skip)]
    pub images: Vec<ImageRecord>,
}

fn load_records<T: serde::de::DeserializeOwned>(file: std::path::PathBuf) -> Vec<T> {
    let Ok(raw) = fs::read(&file) else { return Vec::new() };
    if let Ok(records) = serde_json::from_slice(&raw) {
        return records;
    }
    // Preserve the original before a later save can discard unreadable records.
    let _ = fs::write(file.with_extension("json.invalid"), &raw);
    serde_json::from_slice::<Vec<serde_json::Value>>(&raw)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|row| serde_json::from_value(row).ok())
        .collect()
}

pub fn atomic_json(path: &std::path::Path, value: &impl Serialize) -> Result<(), String> {
    let dir = path.parent().ok_or("本地存储路径无效")?;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
    serde_json::to_writer(tmp.as_file_mut(), value).map_err(|e| e.to_string())?;
    tmp.as_file().sync_all().map_err(|e| e.to_string())?;
    tmp.persist(path).map_err(|e| e.error.to_string())?;
    Ok(())
}

impl Store {
    pub fn load() -> Self {
        let conversations = load_records(conversations_file());
        let images = load_records(images_index_file());
        Self {
            conversations,
            images,
        }
    }

    pub fn save_conversations(&self) {
        let _ = self.checkpoint();
    }

    pub fn checkpoint(&self) -> Result<(), String> {
        atomic_json(&conversations_file(), &self.conversations)
    }

    pub fn save_images(&self) {
        let _ = fs::create_dir_all(images_dir());
        if let Ok(json) = serde_json::to_string_pretty(&self.images) {
            let _ = fs::write(images_index_file(), json);
        }
    }

    pub fn conversation(&self, id: &str) -> Option<&Conversation> {
        self.conversations.iter().find(|c| c.id == id)
    }

    pub fn conversation_mut(&mut self, id: &str) -> Option<&mut Conversation> {
        self.conversations.iter_mut().find(|c| c.id == id)
    }

    pub fn insert_conversation(&mut self, conv: Conversation) {
        self.conversations.insert(0, conv);
    }

    pub fn delete_conversation(&mut self, id: &str) {
        self.conversations.retain(|c| c.id != id);
    }

    pub fn touch(&mut self, id: &str) {
        if let Some(c) = self.conversation_mut(id) {
            c.updated_at = now_secs();
        }
        // Keep most recently updated first.
        self.conversations.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    }
}

pub fn format_relative(ts: i64) -> String {
    let now = now_secs();
    let diff = now.saturating_sub(ts).max(0);
    if diff < 60 {
        "刚刚".into()
    } else if diff < 3600 {
        format!("{} 分钟前", diff / 60)
    } else if diff < 86_400 {
        format!("{} 小时前", diff / 3600)
    } else if diff < 7 * 86_400 {
        format!("{} 天前", diff / 86_400)
    } else if let Some(dt) = DateTime::from_timestamp(ts, 0) {
        let local: DateTime<Local> = dt.with_timezone(&Local);
        local.format("%m-%d").to_string()
    } else {
        String::new()
    }
}

pub fn format_datetime(ts: i64) -> String {
    DateTime::from_timestamp(ts, 0)
        .map(|dt| {
            let local: DateTime<Local> = dt.with_timezone(&Local);
            local.format("%Y-%m-%d %H:%M").to_string()
        })
        .unwrap_or_default()
}

#[allow(dead_code)]
pub fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{config_file, Config};

    #[test]
    fn history_and_settings_roundtrip() {
        // Run file operations in a child so parallel tests never share environment overrides.
        if std::env::var_os("OPENLAB_TEST_CHILD").is_none() {
            let dir = std::env::temp_dir().join(new_id("openlab_中文"));
            fs::create_dir(&dir).unwrap();
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "storage::tests::history_and_settings_roundtrip"])
                .env("OPENLAB_TEST_CHILD", &dir)
                .env("OPENLAB_DATA_DIR", &dir)
                .env_remove("OPENLAB_MODEL").env_remove("OPENAI_MODEL")
                .env_remove("OPENLAB_API_KEY").env_remove("OPENAI_API_KEY")
                .env_remove("OPENLAB_BASE_URL").env_remove("OPENAI_BASE_URL")
                .status().unwrap();
            fs::remove_dir_all(dir).unwrap();
            assert!(status.success());
            return;
        }
        assert_eq!(data_dir(), std::path::PathBuf::from(std::env::var_os("OPENLAB_TEST_CHILD").unwrap()));
        assert_eq!(data_dir().parent(), Some(std::env::temp_dir().as_path()));
        let mut cfg = Config::default();
        cfg.display_name = "研究员🦀".into();
        cfg.save();
        assert_eq!(Config::load().display_name, cfg.display_name);
        let mut store = Store::default();
        let mut conv = Conversation::new("中文", "测试");
        conv.messages.push(Message::user("你好🌍", vec![]));
        let id = conv.id.clone();
        store.insert_conversation(conv);
        store.save_conversations();
        assert_eq!(Store::load().conversation(&id).unwrap().last_user_prompt(), Some("你好🌍"));
        let mut rows = serde_json::to_value(&store.conversations).unwrap();
        rows.as_array_mut().unwrap().push(serde_json::json!({"id": null}));
        fs::write(conversations_file(), rows.to_string()).unwrap();
        assert!(Store::load().conversation(&id).is_some());
        assert_eq!(fs::read_to_string(conversations_file().with_extension("json.invalid")).unwrap(), rows.to_string());
        store.delete_conversation(&id);
        store.save_conversations();
        assert!(Store::load().conversations.is_empty());
        fs::write(config_file(), r#"{"display_name":"中文","temperature":"oops"}"#).unwrap();
        assert_eq!(Config::load().display_name, "中文");
    }

    #[test]
    fn extreme_history_timestamp() {
        assert_eq!(format_relative(i64::MIN), "");
    }
}
