use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const BOOTSTRAP_KEY: &str = "__OSS_BOOTSTRAP__";
pub const DEFAULT_LOGO: &str = "icons/icon.png";
pub const RELEASE_NOTES_URL: &str =
    "https://oss-browser-attachment.oss-cn-hangzhou.aliyuncs.com/release-notes/";
pub const UPGRADE_URL: &str =
    "https://oss-browser-attachment.oss-cn-hangzhou.aliyuncs.com/upgrade.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BootstrapSnapshot {
    #[serde(rename = "appId")]
    pub app_id: String,
    #[serde(rename = "appVersion")]
    pub app_version: String,
    #[serde(rename = "appTitle")]
    pub app_title: String,
    pub logo: String,
    #[serde(rename = "aboutHtml")]
    pub about_html: String,
    #[serde(rename = "configPath")]
    pub config_path: String,
    #[serde(rename = "releaseNotesUrl")]
    pub release_notes_url: String,
    #[serde(rename = "upgradeUrl")]
    pub upgrade_url: String,
    pub locales: Value,
    pub platform: String,
    #[serde(rename = "isDev")]
    pub is_dev: bool,
}

impl BootstrapSnapshot {
    pub fn new(
        app_id: impl Into<String>,
        app_version: impl Into<String>,
        app_title: impl Into<String>,
        config_path: impl Into<String>,
        is_dev: bool,
    ) -> Self {
        Self {
            app_id: app_id.into(),
            app_version: app_version.into(),
            app_title: app_title.into(),
            logo: DEFAULT_LOGO.to_string(),
            about_html: String::new(),
            config_path: config_path.into(),
            release_notes_url: RELEASE_NOTES_URL.to_string(),
            upgrade_url: UPGRADE_URL.to_string(),
            locales: bundled_locales(),
            platform: platform_name(),
            is_dev,
        }
    }

    pub fn from_json(raw: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(raw)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn build_script(&self) -> String {
        format!("window.{BOOTSTRAP_KEY} = {};", self.to_json())
    }
}

pub const LOCALES_JSON: &str = include_str!("../assets/locales.json");

pub fn bundled_locales() -> Value {
    serde_json::from_str(LOCALES_JSON).unwrap_or_else(|_| Value::Object(serde_json::Map::new()))
}

pub fn platform_name() -> String {
    match std::env::consts::OS {
        "windows" => "win32".to_string(),
        "macos" => "darwin".to_string(),
        other => other.to_string(),
    }
}

pub fn default_config_path(home: Option<PathBuf>) -> String {
    crate::paths::default_data_dir_with_home(home)
        .to_string_lossy()
        .to_string()
}

pub fn install<R: tauri::Runtime>(webview: &tauri::Webview<R>, snapshot: &BootstrapSnapshot) {
    let _ = webview.eval(snapshot.build_script());
}
