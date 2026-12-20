use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use crate::db::DbManager;
use crate::models::HealthCheckProgress;
use crate::services::asset::AssetService;
use crate::services::enrichment::EnrichmentService;
use crate::services::metadata::MetadataService;
use crate::services::password::PasswordService;

pub struct AuditorState {
    pub progress: Mutex<HealthCheckProgress>,
    pub should_stop: AtomicBool,
}

impl AuditorState {
    pub fn new() -> Self {
        Self {
            progress: Mutex::new(HealthCheckProgress {
                is_running: false,
                total: 0,
                checked: 0,
                dead_count: 0,
                error_count: 0,
                current_url: None,
                started_at: None,
            }),
            should_stop: AtomicBool::new(false),
        }
    }
}

pub struct AppState {
    pub app_data_dir: PathBuf,
    pub db: Arc<DbManager>,
    pub password: Arc<PasswordService>,
    pub assets: Arc<AssetService>,
    pub metadata: Arc<MetadataService>,
    pub enrichment: Arc<EnrichmentService>,
    pub auditor: Arc<AuditorState>,
}

impl AppState {
    pub fn new(app_data_dir: PathBuf) -> Result<Self, crate::error::AppError> {
        let db = Arc::new(DbManager::new(&app_data_dir)?);
        let password = Arc::new(PasswordService::new(&app_data_dir));
        let assets = Arc::new(AssetService::new(&app_data_dir));
        let metadata = Arc::new(MetadataService::new());
        let enrichment = Arc::new(EnrichmentService::new());
        let auditor = Arc::new(AuditorState::new());

        Ok(Self {
            app_data_dir,
            db,
            password,
            assets,
            metadata,
            enrichment,
            auditor,
        })
    }
}
