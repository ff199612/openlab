use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::PathBuf;

pub const APP_NAME: &str = "OpenLab";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    Light,
    Dark,
}

impl Default for ThemeMode {
    fn default() -> Self {
        Self::Light
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Config {
    #[serde(default = "default_provider")]
    pub provider: String,
    #[serde(default = "default_base_url")]
    pub base_url: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default = "default_models")]
    pub models: Vec<String>,
    #[serde(default = "default_model")]
    pub default_model: String,
    #[serde(default = "default_system_prompt")]
    pub system_prompt: String,
    #[serde(default = "default_temperature")]
    pub temperature: f32,
    #[serde(default)]
    pub theme: ThemeMode,
    #[serde(default = "default_display_name")]
    pub display_name: String,
    #[serde(default)]
    pub workspace: Option<String>,
    #[serde(default = "default_effort")]
    pub effort: String,
    #[serde(default = "default_mode")]
    pub mode: String,
    #[serde(default = "default_context")]
    pub context: String,
    #[serde(default = "default_image_model")]
    pub image_model: String,
    #[serde(default = "default_image_size")]
    pub image_size: String,
    #[serde(default = "default_sidebar_open")]
    pub sidebar_open: bool,
    #[serde(default = "default_sidebar_width")]
    pub sidebar_width: f32,
}

fn default_provider() -> String {
    "ollama".into()
}
fn default_base_url() -> String {
    "http://127.0.0.1:11434/v1".into()
}
fn default_models() -> Vec<String> {
    vec!["qwen2.5:7b".into(), "llama3.2:3b".into()]
}
fn default_model() -> String {
    "qwen2.5:7b".into()
}
pub fn default_system_prompt() -> String {
    "你是 OpenLab 科研助手，擅长推理、计算与端到端研究。请用中文回答（除非用户使用其他语言），结构清晰、严谨、可执行；不确定时明确说明假设。".into()
}
fn default_temperature() -> f32 {
    0.7
}
fn default_display_name() -> String {
    "本地用户".into()
}
pub fn default_effort() -> String {
    "medium".into()
}
pub fn default_mode() -> String {
    "solo".into()
}
pub fn default_context() -> String {
    "256k".into()
}
fn default_image_model() -> String {
    "dall-e-3".into()
}
fn default_image_size() -> String {
    "1024x1024".into()
}
fn default_sidebar_open() -> bool {
    true
}
fn default_sidebar_width() -> f32 {
    SIDEBAR_DEFAULT
}

impl Default for Config {
    fn default() -> Self {
        Self {
            provider: default_provider(),
            base_url: default_base_url(),
            api_key: String::new(),
            models: default_models(),
            default_model: default_model(),
            system_prompt: default_system_prompt(),
            temperature: default_temperature(),
            theme: ThemeMode::default(),
            display_name: default_display_name(),
            workspace: None,
            effort: default_effort(),
            mode: default_mode(),
            context: default_context(),
            image_model: default_image_model(),
            image_size: default_image_size(),
            sidebar_open: true,
            sidebar_width: default_sidebar_width(),
        }
    }
}

impl Config {
    /// Load settings from the local data folder, then apply deployment-friendly
    /// environment overrides (OPENLAB_* or standard OPENAI_* variables).
    pub fn load() -> Self {
        let mut cfg = fs::read_to_string(config_file())
            .ok()
            .and_then(|s| {
                let mut value: serde_json::Value = serde_json::from_str(&s).ok()?;
                // An invalid generation preference must not reset the connection profile.
                if let Some(fields) = value.as_object_mut() {
                    for key in ["temperature", "sidebar_width"] {
                        if fields.get(key).is_some_and(|v| !v.is_number()) {
                            fields.remove(key);
                        }
                    }
                }
                serde_json::from_value::<Config>(value).ok()
            })
            .unwrap_or_default();
        if let Ok(v) = env::var("OPENLAB_BASE_URL").or_else(|_| env::var("OPENAI_BASE_URL")) {
            if !v.trim().is_empty() {
                cfg.base_url = v;
            }
        }
        if let Ok(v) = env::var("OPENLAB_API_KEY").or_else(|_| env::var("OPENAI_API_KEY")) {
            cfg.api_key = v;
        }
        if let Ok(v) = env::var("OPENLAB_MODEL").or_else(|_| env::var("OPENAI_MODEL")) {
            if !v.trim().is_empty() {
                cfg.default_model = v.clone();
                if !cfg.models.iter().any(|m| m == &v) {
                    cfg.models.insert(0, v);
                }
            }
        }
        cfg.base_url = normalize_base_url(&cfg.base_url);
        if cfg.models.is_empty() {
            cfg.models = default_models();
        }
        if cfg.default_model.trim().is_empty() {
            cfg.default_model = cfg.models[0].clone();
        }
        cfg.sidebar_width = cfg.sidebar_width.clamp(SIDEBAR_MIN, SIDEBAR_MAX);
        cfg.temperature = cfg.temperature.clamp(0.0, 2.0);
        cfg
    }

    pub fn save(&self) {
        let _ = fs::create_dir_all(data_dir());
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(config_file(), json);
        }
    }

    pub fn model(&self) -> &str {
        if self.default_model.trim().is_empty() {
            self.models.first().map(String::as_str).unwrap_or("")
        } else {
            &self.default_model
        }
    }

    pub fn context_tokens(&self) -> usize {
        match self.context.as_str() {
            "512k" => 512_000,
            "1m" => 1_000_000,
            _ => 256_000,
        }
    }

    pub fn set_provider_preset(&mut self, preset: Preset, keep_key: bool) {
        self.provider = preset.key().to_string();
        self.base_url = preset.base_url().to_string();
        let suggested = preset.models();
        if !suggested.is_empty() {
            self.models = suggested.iter().map(|s| s.to_string()).collect();
            self.default_model = self.models[0].clone();
        }
        if !keep_key && !preset.needs_key() {
            self.api_key.clear();
        }
    }
}

pub const SIDEBAR_MIN: f32 = 200.0;
pub const SIDEBAR_MAX: f32 = 400.0;
pub const SIDEBAR_DEFAULT: f32 = 240.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    DeepSeek,
    OpenAi,
    OpenRouter,
    Ollama,
    LmStudio,
    Vllm,
    Custom,
}

impl Preset {
    pub const ALL: [Preset; 7] = [
        Preset::DeepSeek,
        Preset::OpenAi,
        Preset::OpenRouter,
        Preset::Ollama,
        Preset::LmStudio,
        Preset::Vllm,
        Preset::Custom,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Preset::DeepSeek => "deepseek",
            Preset::OpenAi => "openai",
            Preset::OpenRouter => "openrouter",
            Preset::Ollama => "ollama",
            Preset::LmStudio => "lmstudio",
            Preset::Vllm => "vllm",
            Preset::Custom => "custom",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Preset::DeepSeek => "DeepSeek",
            Preset::OpenAi => "OpenAI",
            Preset::OpenRouter => "OpenRouter",
            Preset::Ollama => "Ollama 本地",
            Preset::LmStudio => "LM Studio",
            Preset::Vllm => "vLLM / 内网",
            Preset::Custom => "自定义",
        }
    }

    pub fn base_url(self) -> &'static str {
        match self {
            Preset::DeepSeek => "https://api.deepseek.com/v1",
            Preset::OpenAi => "https://api.openai.com/v1",
            Preset::OpenRouter => "https://openrouter.ai/api/v1",
            Preset::Ollama => "http://127.0.0.1:11434/v1",
            Preset::LmStudio => "http://127.0.0.1:1234/v1",
            Preset::Vllm => "http://192.168.1.100:8000/v1",
            Preset::Custom => "",
        }
    }

    pub fn models(self) -> Vec<&'static str> {
        match self {
            Preset::DeepSeek => vec!["deepseek-chat", "deepseek-reasoner"],
            Preset::OpenAi => vec!["gpt-4o-mini", "gpt-4o", "gpt-4.1-mini"],
            Preset::OpenRouter => vec!["openai/gpt-4o-mini", "anthropic/claude-3.5-sonnet"],
            Preset::Ollama => vec!["qwen2.5:7b", "llama3.2:3b"],
            Preset::LmStudio => vec!["local-model"],
            Preset::Vllm => vec!["Qwen2.5-7B-Instruct"],
            Preset::Custom => Vec::new(),
        }
    }

    pub fn needs_key(self) -> bool {
        matches!(
            self,
            Preset::DeepSeek | Preset::OpenAi | Preset::OpenRouter
        )
    }

    pub fn from_key(key: &str) -> Self {
        Self::ALL
            .iter()
            .copied()
            .find(|p| p.key() == key)
            .unwrap_or(Preset::Custom)
    }

    pub fn hint(self) -> &'static str {
        match self {
            Preset::DeepSeek => "需要 API Key；模型如 deepseek-chat、deepseek-reasoner",
            Preset::OpenAi => "需要 API Key；也可填写组织内网关地址",
            Preset::OpenRouter => "需要 API Key；可使用其聚合的多种模型",
            Preset::Ollama => "本机或内网 Ollama，API Key 可留空",
            Preset::LmStudio => "本机 LM Studio 的本地服务，API Key 可留空",
            Preset::Vllm => "内网 vLLM / SGLang / 其他 OpenAI 兼容服务",
            Preset::Custom => "任意 OpenAI 兼容服务；可填内网 HTTP 地址",
        }
    }
}

/// Strip a pasted `/chat/completions` suffix and trailing slashes.
pub fn normalize_base_url(input: &str) -> String {
    let mut s = input.trim().trim_end_matches('/').to_string();
    for suffix in ["/chat/completions", "/completions"] {
        if s.ends_with(suffix) {
            s.truncate(s.len() - suffix.len());
            break;
        }
    }
    s.trim_end_matches('/').to_string()
}

pub fn data_dir() -> PathBuf {
    if let Ok(dir) = env::var("OPENLAB_DATA_DIR") {
        if !dir.trim().is_empty() {
            return PathBuf::from(dir);
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = env::var("APPDATA") {
            if !appdata.trim().is_empty() {
                return PathBuf::from(appdata).join("OpenLab");
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = env::var("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("OpenLab");
        }
    }
    if let Ok(xdg) = env::var("XDG_CONFIG_HOME") {
        if !xdg.trim().is_empty() {
            return PathBuf::from(xdg).join("openlab");
        }
    }
    if let Ok(home) = env::var("HOME") {
        return PathBuf::from(home).join(".openlab");
    }
    PathBuf::from(".openlab")
}

pub fn config_file() -> PathBuf {
    data_dir().join("settings.json")
}

pub fn conversations_file() -> PathBuf {
    data_dir().join("conversations.json")
}

pub fn images_dir() -> PathBuf {
    data_dir().join("images")
}

pub fn images_index_file() -> PathBuf {
    images_dir().join("index.json")
}

pub fn effort_label(id: &str) -> &'static str {
    match id {
        "low" => "低",
        "medium" => "中",
        "high" => "高",
        "xhigh" => "极高",
        "max" => "极限",
        _ => "中",
    }
}

pub fn mode_label(id: &str) -> &'static str {
    match id {
        "quick" => "快速",
        "solo" => "单体",
        "delegate" => "委派",
        "cluster" => "集群",
        _ => "单体",
    }
}

pub fn mode_description(id: &str) -> &'static str {
    match id {
        "quick" => "直接回答，不调用工具。适合简单提问。",
        "solo" => "带附件、生成 Word 或 /任务 时规划并执行；普通问题直接回答。",
        "delegate" => "规划后逐节委派独立模型请求，汇总并校验。",
        "cluster" => "按计划并行撰写，最多同时两节，按原序汇总。",
        _ => "",
    }
}

pub fn context_label(id: &str) -> &'static str {
    match id {
        "256k" => "256K",
        "512k" => "512K",
        "1m" => "1M",
        _ => "256K",
    }
}

pub fn effort_ids() -> [&'static str; 5] {
    ["low", "medium", "high", "xhigh", "max"]
}

pub fn mode_ids() -> [&'static str; 4] {
    ["quick", "solo", "delegate", "cluster"]
}

pub fn context_ids() -> [&'static str; 3] {
    ["256k", "512k", "1m"]
}

pub fn parse_models_input(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for part in text.split(|c| c == ',' || c == '\n' || c == '，') {
        let m = part.trim();
        if !m.is_empty() && !out.iter().any(|x| x == m) {
            out.push(m.to_string());
        }
    }
    out
}
