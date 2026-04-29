//! 配置加载：环境变量 + `~/.config/claude-tui/config.toml`。

use std::path::PathBuf;

use serde::Deserialize;

#[derive(Debug, Default, Deserialize)]
pub struct Config {
    pub api_key: Option<String>,
    pub model: Option<String>,
    pub system: Option<String>,
    #[serde(default = "default_max_tokens")]
    pub max_tokens: u32,
}

fn default_max_tokens() -> u32 {
    4096
}

impl Config {
    pub fn load() -> color_eyre::Result<Self> {
        // 默认值 + 环境变量
        let mut cfg = Config {
            api_key: std::env::var("ANTHROPIC_API_KEY").ok(),
            model: None,
            system: None,
            max_tokens: default_max_tokens(),
        };

        // 配置文件覆盖
        if let Some(path) = config_path() {
            if path.exists() {
                let content = std::fs::read_to_string(&path)?;
                let from_file: Config = toml::from_str(&content)?;
                if from_file.api_key.is_some() {
                    cfg.api_key = from_file.api_key;
                }
                if from_file.model.is_some() {
                    cfg.model = from_file.model;
                }
                if from_file.system.is_some() {
                    cfg.system = from_file.system;
                }
                cfg.max_tokens = from_file.max_tokens;
            }
        }
        Ok(cfg)
    }

    pub fn api_key(&self) -> color_eyre::Result<&str> {
        self.api_key.as_deref().ok_or_else(|| {
            color_eyre::eyre::eyre!(
                "未找到 API key。请设置环境变量 ANTHROPIC_API_KEY，\
                 或在 ~/.config/claude-tui/config.toml 中写 api_key = \"...\""
            )
        })
    }

    pub fn model(&self) -> &str {
        self.model.as_deref().unwrap_or("claude-sonnet-4-6")
    }
}

fn config_path() -> Option<PathBuf> {
    directories::ProjectDirs::from("dev", "codecow", "claude-tui")
        .map(|d| d.config_dir().join("config.toml"))
}
