use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Notebook {
    pub id: i64,
    pub name: String,
    pub color: Option<String>,
    pub created_at: i64,
    pub clip_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Clip {
    pub id: i64,
    pub title: Option<String>,
    pub content: String,
    pub summary: Option<String>,
    pub category: Option<String>,
    pub notes: String,
    pub source_type: String,
    pub source_app: Option<String>,
    pub source_url: Option<String>,
    pub source_title: Option<String>,
    pub notebook_id: Option<i64>,
    pub notebook_name: Option<String>,
    pub tags: Vec<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CaptureContext {
    pub app_name: Option<String>,
    pub bundle_id: Option<String>,
    pub url: Option<String>,
    pub title: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ClipFilter {
    pub notebook_id: Option<i64>,
    pub source_type: Option<String>,
    pub tag: Option<String>,
    pub query: Option<String>,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ClipUpdate {
    pub title: Option<String>,
    pub content: Option<String>,
    pub notes: Option<String>,
    pub notebook_id: Option<i64>,
    pub tags: Option<Vec<String>>,
    pub summary: Option<String>,
    pub category: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiSuggestion {
    #[serde(default)]
    pub title: String,
    pub summary: String,
    pub category: String,
    pub tags: Vec<String>,
    pub notebook: Option<String>,
}
