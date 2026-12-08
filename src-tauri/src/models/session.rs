use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TabState {
    pub id: String,
    pub note_id: Option<String>,
    pub title: String,
    pub content: String,
    pub is_dirty: bool,
    #[serde(default)]
    pub cursor_line: usize,
    #[serde(default)]
    pub cursor_ch: usize,
    #[serde(default)]
    pub scroll_top: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionState {
    pub tabs: Vec<TabState>,
    pub active_tab_id: Option<String>,
    #[serde(default = "default_sidebar_width")]
    pub sidebar_width: u32,
    #[serde(default = "default_notelist_width")]
    pub note_list_width: u32,
    #[serde(default)]
    pub sidebar_collapsed: bool,
    #[serde(default)]
    pub note_list_collapsed: bool,
    pub selected_folder_id: Option<String>,
    pub selected_tag: Option<String>,
    pub selected_smart_folder: Option<String>,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_view_mode")]
    pub view_mode: String,
    #[serde(default = "default_word_wrap")]
    pub word_wrap: bool,
    #[serde(default = "default_true")]
    pub auto_follow_active_tab: bool,
    #[serde(default = "default_font_size")]
    pub font_size: u32,
    #[serde(default = "default_line_height")]
    pub line_height: f64,
    #[serde(default = "default_paragraph_spacing")]
    pub paragraph_spacing: f64,
    #[serde(default = "default_startup_view")]
    pub startup_view: String,
    #[serde(default = "default_true")]
    pub confirm_tag_delete: bool,
    #[serde(default = "default_true")]
    pub confirm_permanent_delete: bool,
    #[serde(default = "default_density")]
    pub density: String,
    #[serde(default)]
    pub zoom_level: Option<u32>,
    #[serde(default)]
    pub sort_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_ui_colors: Option<serde_json::Value>,
}

fn default_sidebar_width() -> u32 { 240 }
fn default_notelist_width() -> u32 { 300 }
fn default_theme() -> String { "lavender".to_string() }
fn default_view_mode() -> String { "list".to_string() }
fn default_word_wrap() -> bool { true }
fn default_font_size() -> u32 { 15 }
fn default_line_height() -> f64 { 1.3 }
fn default_paragraph_spacing() -> f64 { 0.0 }
fn default_startup_view() -> String { "all".to_string() }
fn default_density() -> String { "comfortable".to_string() }
fn default_true() -> bool { true }
