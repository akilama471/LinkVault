use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bookmark {
    pub id: i64,
    pub url: String,
    pub title: Option<String>,
    pub description: Option<String>,
    pub domain_id: Option<i64>,
    pub thumbnail_path: Option<String>,
    pub preview_path: Option<String>,
    pub is_favorite: bool,
    pub is_important: bool,
    pub notes: Option<String>,
    pub hide_mode: i64,
    pub deleted_at: Option<String>,
    pub http_status: Option<i64>,
    pub health_status: Option<String>,
    pub health_error: Option<String>,
    pub last_checked_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Domain {
    pub id: i64,
    pub domain: String,
    pub display_name: Option<String>,
    pub favicon_path: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tag {
    pub id: i64,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bookmark_count: Option<i64>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Collection {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bookmark_count: Option<i64>,
    pub deleted_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrphanAssetInfo {
    pub filename: String,
    pub size_bytes: u64,
    pub modified_at: String,
    pub asset_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetStorageStats {
    pub total_files: usize,
    pub total_size_bytes: u64,
    pub active_files: usize,
    pub active_size_bytes: u64,
    pub orphan_files: usize,
    pub orphan_size_bytes: u64,
    pub orphans: Vec<OrphanAssetInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VacuumResult {
    pub deleted_count: usize,
    pub reclaimed_bytes: u64,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointResult {
    pub busy: i64,
    pub log: i64,
    pub checkpointed: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseStorageStats {
    pub db_size_bytes: u64,
    pub wal_size_bytes: u64,
    pub shm_size_bytes: u64,
    pub total_size_bytes: u64,
    pub page_count: i64,
    pub page_size: i64,
    pub freelist_count: i64,
    pub freelist_size_bytes: u64,
    pub journal_mode: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseOptimizationResult {
    pub before_size_bytes: u64,
    pub after_size_bytes: u64,
    pub reclaimed_bytes: u64,
    pub checkpoint_result: CheckpointResult,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthCheckProgress {
    pub is_running: bool,
    pub total: usize,
    pub checked: usize,
    pub dead_count: usize,
    pub error_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditSummary {
    pub total_bookmarks: usize,
    pub healthy_count: usize,
    pub dead_count: usize,
    pub server_error_count: usize,
    pub dns_error_count: usize,
    pub timeout_count: usize,
    pub unreachable_count: usize,
    pub unchecked_count: usize,
    pub exact_duplicates_count: usize,
    pub normalized_duplicates_count: usize,
    pub duplicate_group_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateGroup {
    pub normalized_url: String,
    pub match_type: String,
    pub difference_reasons: Vec<String>,
    pub bookmarks: Vec<Bookmark>,
    pub primary_bookmark_id: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportFilterOptions {
    pub format: String,
    pub scope: String,
    pub collection_id: Option<i64>,
    pub tag_id: Option<i64>,
    pub include_recycle_bin: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HtmlImportResult {
    pub imported: usize,
    pub duplicates: usize,
    pub total: usize,
    pub collections_created: usize,
    pub tags_created: usize,
}
