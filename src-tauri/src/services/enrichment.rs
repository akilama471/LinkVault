use futures::stream::{self, StreamExt};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};

use crate::db::DbManager;
use crate::services::asset::AssetService;
use crate::services::metadata::MetadataService;
use crate::services::password::PasswordService;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobLog {
    pub id: u64,
    pub timestamp: String,
    pub bookmark_id: i64,
    pub url: String,
    pub status: String,
    pub message: String,
}

pub struct EnrichmentService {
    is_processing: AtomicBool,
    has_pending: AtomicBool,
    should_stop: AtomicBool,
    logs: Mutex<Vec<JobLog>>,
    log_counter: AtomicU64,
}

impl EnrichmentService {
    pub fn new() -> Self {
        Self {
            is_processing: AtomicBool::new(false),
            has_pending: AtomicBool::new(false),
            should_stop: AtomicBool::new(false),
            logs: Mutex::new(Vec::new()),
            log_counter: AtomicU64::new(0),
        }
    }

    pub fn get_logs(&self) -> Vec<JobLog> {
        self.logs.lock().map(|l| l.clone()).unwrap_or_default()
    }

    pub fn stop(&self) {
        self.should_stop.store(true, Ordering::SeqCst);
    }

    fn push_log(&self, app: &AppHandle, bookmark_id: i64, url: &str, status: &str, message: &str) {
        let id = self.log_counter.fetch_add(1, Ordering::SeqCst) + 1;
        let entry = JobLog {
            id,
            timestamp: chrono::Utc::now().to_rfc3339(),
            bookmark_id,
            url: url.to_string(),
            status: status.to_string(),
            message: message.to_string(),
        };
        if let Ok(mut logs) = self.logs.lock() {
            logs.insert(0, entry);
            if logs.len() > 200 {
                logs.truncate(200);
            }
        }
        let _ = app.emit("jobs:logs-updated", ());
    }

    pub fn start_job(
        self: &Arc<Self>,
        app: AppHandle,
        db: Arc<DbManager>,
        password: Arc<PasswordService>,
        assets: Arc<AssetService>,
        metadata: Arc<MetadataService>,
    ) {
        if self.is_processing.swap(true, Ordering::SeqCst) {
            self.has_pending.store(true, Ordering::SeqCst);
            return;
        }
        self.should_stop.store(false, Ordering::SeqCst);
        let svc = Arc::clone(self);

        tauri::async_runtime::spawn(async move {
            loop {
                svc.has_pending.store(false, Ordering::SeqCst);
                if !password.is_auth(&db) || !db.is_database_open() {
                    break;
                }

                let pending: Vec<(i64, String, Option<String>, Option<String>)> = db
                    .with_db(|conn| {
                        let mut stmt = conn.prepare(
                            "SELECT id, url, title, description FROM bookmarks WHERE thumbnail_path = 'pending' AND deleted_at IS NULL ORDER BY id DESC LIMIT 50",
                        )?;
                        let rows = stmt.query_map([], |r| {
                            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
                        })?;
                        let mut out = Vec::new();
                        for row in rows {
                            out.push(row?);
                        }
                        Ok(out)
                    })
                    .unwrap_or_default();

                if pending.is_empty() {
                    if !svc.has_pending.load(Ordering::SeqCst) {
                        break;
                    }
                    continue;
                }

                let spa_enabled = db
                    .with_db(|conn| {
                        let val: Option<String> = conn
                            .query_row(
                                "SELECT value FROM application_settings WHERE key = 'spa_fallback'",
                                [],
                                |r| r.get(0),
                            )
                            .ok();
                        Ok(val.map(|v| v == "true" || v == "1").unwrap_or(false))
                    })
                    .unwrap_or(false);

                let mut tasks = stream::iter(pending.into_iter())
                    .map(|(bm_id, url, cur_title, cur_desc)| {
                        let svc = Arc::clone(&svc);
                        let app = app.clone();
                        let db = Arc::clone(&db);
                        let password = Arc::clone(&password);
                        let assets = Arc::clone(&assets);
                        let metadata = Arc::clone(&metadata);
                        async move {
                            if svc.should_stop.load(Ordering::SeqCst) || !password.is_auth(&db) {
                                return;
                            }

                            svc.push_log(&app, bm_id, &url, "processing", "Fetching metadata...");
                            let meta = metadata.extract_metadata(&url, spa_enabled).await;

                            if svc.should_stop.load(Ordering::SeqCst) || !password.is_auth(&db) {
                                return;
                            }

                            let mut preview_path: Option<String> = None;
                            let mut thumb_path: Option<String> = None;

                            if let Some(ref img_url) = meta.preview_image_url {
                                if let Some(prev) =
                                    assets.download_image(img_url, "prev", Some(&url)).await
                                {
                                    thumb_path = assets.generate_thumbnail(&prev);
                                    preview_path = Some(prev);
                                }
                            } else if let Some(ref shot_bytes) = meta.screenshot_bytes {
                                if let Some(prev) = assets.save_buffer_as_webp(shot_bytes, "prev")
                                {
                                    thumb_path = assets.generate_thumbnail(&prev);
                                    preview_path = Some(prev);
                                }
                            }

                            let domain_id: Option<i64> = db
                                .with_db(|conn| {
                                    let existing: Option<(i64, Option<String>)> = conn
                                        .query_row(
                                            "SELECT id, favicon_path FROM domains WHERE domain = ?1",
                                            [&meta.domain],
                                            |r| Ok((r.get(0)?, r.get(1)?)),
                                        )
                                        .ok();
                                    if let Some((did, _)) = existing {
                                        Ok(Some(did))
                                    } else {
                                        conn.execute(
                                            "INSERT INTO domains (domain) VALUES (?1)",
                                            [&meta.domain],
                                        )?;
                                        Ok(Some(conn.last_insert_rowid()))
                                    }
                                })
                                .ok()
                                .flatten();

                            if let Some(did) = domain_id {
                                let needs_fav = db
                                    .with_db(|conn| {
                                        let fav: Option<String> = conn
                                            .query_row(
                                                "SELECT favicon_path FROM domains WHERE id = ?1",
                                                [did],
                                                |r| r.get(0),
                                            )
                                            .ok()
                                            .flatten();
                                        Ok(fav.is_none())
                                    })
                                    .unwrap_or(false);
                                if needs_fav {
                                    if let Some(ref fav_url) = meta.favicon_url {
                                        if let Some(fav_file) =
                                            assets.download_image(fav_url, "fav", Some(&url)).await
                                        {
                                            let _ = db.with_db(|conn| {
                                                conn.execute(
                                                    "UPDATE domains SET favicon_path = ?1, updated_at = CURRENT_TIMESTAMP WHERE id = ?2",
                                                    rusqlite::params![fav_file, did],
                                                )?;
                                                Ok(())
                                            });
                                            let _ = app.emit("domains:updated", ());
                                        }
                                    }
                                }
                            }

                            let final_title = if !meta.title.is_empty() {
                                Some(meta.title.clone())
                            } else {
                                cur_title
                            };
                            let final_desc = meta.description.clone().or(cur_desc);

                            let _ = db.with_db(|conn| {
                                conn.execute(
                                    "UPDATE bookmarks SET title = ?1, description = ?2, domain_id = COALESCE(?3, domain_id), preview_path = ?4, thumbnail_path = ?5, updated_at = CURRENT_TIMESTAMP WHERE id = ?6",
                                    rusqlite::params![
                                        final_title,
                                        final_desc,
                                        domain_id,
                                        preview_path,
                                        thumb_path,
                                        bm_id
                                    ],
                                )?;
                                Ok(())
                            });

                            svc.push_log(&app, bm_id, &url, "success", "Metadata enriched");
                            let _ = app.emit("bookmarks:updated", ());
                        }
                    })
                    .buffer_unordered(4);

                while tasks.next().await.is_some() {
                    if svc.should_stop.load(Ordering::SeqCst) || !password.is_auth(&db) {
                        break;
                    }
                }

                if !svc.has_pending.load(Ordering::SeqCst) || svc.should_stop.load(Ordering::SeqCst)
                {
                    break;
                }
            }
            svc.is_processing.store(false, Ordering::SeqCst);
        });
    }
}
