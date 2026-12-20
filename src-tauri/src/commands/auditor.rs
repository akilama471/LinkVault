use futures::stream::{self, StreamExt};
use rusqlite::params;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};

use crate::commands::bookmarks::row_to_bookmark;
use crate::error::{AppError, AppResult};
use crate::models::{AuditSummary, Bookmark, DuplicateGroup, HealthCheckProgress};
use crate::state::AppState;
use crate::utils::url_normalizer::normalize_url;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthCheckOptions {
    pub force_recheck: Option<bool>,
    pub only_flagged: Option<bool>,
}

async fn check_single_url(client: &reqwest::Client, url: &str) -> (Option<i64>, String, Option<String>) {
    let res = match client.head(url).send().await {
        Ok(r) if r.status().as_u16() == 405 || r.status().as_u16() == 403 => {
            client.get(url).send().await
        }
        other => other,
    };

    match res {
        Ok(resp) => {
            let code = resp.status().as_u16() as i64;
            if (200..400).contains(&code) {
                (Some(code), "ok".to_string(), None)
            } else if code == 404 || code == 410 {
                (Some(code), "dead".to_string(), Some(format!("HTTP {code}")))
            } else if code >= 500 {
                (
                    Some(code),
                    "server_error".to_string(),
                    Some(format!("HTTP {code}")),
                )
            } else {
                (Some(code), "ok".to_string(), None)
            }
        }
        Err(e) => {
            if e.is_timeout() {
                (None, "timeout".to_string(), Some("Request timed out".into()))
            } else if e.is_connect() {
                (None, "dns_error".to_string(), Some(e.to_string()))
            } else {
                (None, "unreachable".to_string(), Some(e.to_string()))
            }
        }
    }
}

#[tauri::command]
pub async fn auditor_start_health_check(
    app: AppHandle,
    state: State<'_, AppState>,
    options: Option<HealthCheckOptions>,
) -> AppResult<bool> {
    state.password.check_auth(&state.db)?;

    {
        let prog = state
            .auditor
            .progress
            .lock()
            .map_err(|_| AppError::Message("auditor lock poisoned".into()))?;
        if prog.is_running {
            return Ok(false);
        }
    }

    let opts = options.unwrap_or(HealthCheckOptions {
        force_recheck: None,
        only_flagged: None,
    });
    let force_recheck = opts.force_recheck.unwrap_or(false);
    let only_flagged = opts.only_flagged.unwrap_or(false);

    let targets: Vec<(i64, String)> = state.db.with_db(|conn| {
        let sql = if only_flagged {
            "SELECT id, url FROM bookmarks WHERE deleted_at IS NULL AND health_status IS NOT NULL AND health_status != 'ok' ORDER BY id ASC"
        } else if force_recheck {
            "SELECT id, url FROM bookmarks WHERE deleted_at IS NULL ORDER BY id ASC"
        } else {
            "SELECT id, url FROM bookmarks WHERE deleted_at IS NULL AND health_status IS NULL ORDER BY id ASC"
        };
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    })?;

    let total = targets.len();
    state.auditor.should_stop.store(false, Ordering::SeqCst);
    {
        let mut prog = state
            .auditor
            .progress
            .lock()
            .map_err(|_| AppError::Message("auditor lock poisoned".into()))?;
        *prog = HealthCheckProgress {
            is_running: true,
            total,
            checked: 0,
            dead_count: 0,
            error_count: 0,
            current_url: None,
            started_at: Some(chrono::Utc::now().to_rfc3339()),
        };
        let _ = app.emit("auditor:progress", prog.clone());
    }

    let db = Arc::clone(&state.db);
    let auditor = Arc::clone(&state.auditor);
    let password = Arc::clone(&state.password);

    tauri::async_runtime::spawn(async move {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::limited(5))
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) LinkVault-Auditor/2.0")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        let mut checks = stream::iter(targets.into_iter())
            .map(|(bm_id, url)| {
                let client = client.clone();
                let auditor = Arc::clone(&auditor);
                let db = Arc::clone(&db);
                let password = Arc::clone(&password);
                let app = app.clone();
                async move {
                    if auditor.should_stop.load(Ordering::SeqCst) || !password.is_auth(&db) {
                        return;
                    }
                    if let Ok(mut prog) = auditor.progress.lock() {
                        prog.current_url = Some(url.clone());
                        let _ = app.emit("auditor:progress", prog.clone());
                    }

                    let (http_status, health_status, health_error) =
                        check_single_url(&client, &url).await;

                    if auditor.should_stop.load(Ordering::SeqCst) || !password.is_auth(&db) {
                        return;
                    }

                    let _ = db.with_db(|conn| {
                        conn.execute(
                            "UPDATE bookmarks SET http_status = ?1, health_status = ?2, health_error = ?3, last_checked_at = CURRENT_TIMESTAMP WHERE id = ?4",
                            params![http_status, health_status, health_error, bm_id],
                        )?;
                        Ok(())
                    });

                    if let Ok(mut prog) = auditor.progress.lock() {
                        prog.checked += 1;
                        if health_status == "dead" {
                            prog.dead_count += 1;
                        } else if health_status != "ok" {
                            prog.error_count += 1;
                        }
                        let _ = app.emit("auditor:progress", prog.clone());
                    }
                }
            })
            .buffer_unordered(8);

        while checks.next().await.is_some() {
            if auditor.should_stop.load(Ordering::SeqCst) || !password.is_auth(&db) {
                break;
            }
        }

        if let Ok(mut prog) = auditor.progress.lock() {
            prog.is_running = false;
            prog.current_url = None;
            let _ = app.emit("auditor:progress", prog.clone());
        }
        let _ = app.emit("auditor:updated", ());
        let _ = app.emit("bookmarks:updated", ());
        if let Ok(summary) = compute_summary(&db) {
            let _ = app.emit("auditor:completed", summary);
        }
    });

    Ok(true)
}

#[tauri::command]
pub fn auditor_stop_health_check(state: State<'_, AppState>) -> AppResult<bool> {
    state.password.check_auth(&state.db)?;
    state.auditor.should_stop.store(true, Ordering::SeqCst);
    Ok(true)
}

#[tauri::command]
pub fn auditor_get_progress(state: State<'_, AppState>) -> AppResult<HealthCheckProgress> {
    state.password.check_auth(&state.db)?;
    let prog = state
        .auditor
        .progress
        .lock()
        .map_err(|_| AppError::Message("auditor lock poisoned".into()))?;
    Ok(prog.clone())
}

#[tauri::command]
pub async fn auditor_check_bookmark(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> AppResult<Bookmark> {
    state.password.check_auth(&state.db)?;
    let bm = state.db.with_db(|conn| {
        conn.query_row("SELECT * FROM bookmarks WHERE id = ?1", [id], row_to_bookmark)
            .map_err(|_| AppError::Message("Bookmark not found".into()))
    })?;

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()?;
    let (http_status, health_status, health_error) = check_single_url(&client, &bm.url).await;

    let updated = state.db.with_db(|conn| {
        conn.execute(
            "UPDATE bookmarks SET http_status = ?1, health_status = ?2, health_error = ?3, last_checked_at = CURRENT_TIMESTAMP WHERE id = ?4",
            params![http_status, health_status, health_error, id],
        )?;
        conn.query_row("SELECT * FROM bookmarks WHERE id = ?1", [id], row_to_bookmark)
            .map_err(AppError::from)
    })?;

    let _ = app.emit("auditor:updated", ());
    let _ = app.emit("bookmarks:updated", ());
    Ok(updated)
}

fn compute_duplicates(db: &crate::db::DbManager) -> AppResult<Vec<DuplicateGroup>> {
    let bookmarks = db.with_db(|conn| {
        let mut stmt = conn.prepare(
            "SELECT * FROM bookmarks WHERE deleted_at IS NULL ORDER BY created_at ASC, id ASC",
        )?;
        let rows = stmt.query_map([], row_to_bookmark)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    })?;

    let mut groups: HashMap<String, Vec<Bookmark>> = HashMap::new();
    for bm in bookmarks {
        let norm = normalize_url(&bm.url).normalized_url;
        groups.entry(norm).or_default().push(bm);
    }

    let mut result = Vec::new();
    for (norm_url, list) in groups {
        if list.len() < 2 {
            continue;
        }
        let first_raw = &list[0].url;
        let all_exact = list.iter().all(|b| b.url.eq_ignore_ascii_case(first_raw));
        let mut reasons = Vec::new();
        if !all_exact {
            if list.iter().any(|b| b.url.starts_with("http://"))
                && list.iter().any(|b| b.url.starts_with("https://"))
            {
                reasons.push("Protocol mismatch (http vs https)".to_string());
            }
            if list.iter().any(|b| normalize_url(&b.url).had_www)
                && list.iter().any(|b| !normalize_url(&b.url).had_www)
            {
                reasons.push("www prefix difference".to_string());
            }
            if list.iter().any(|b| !normalize_url(&b.url).removed_tracking_params.is_empty()) {
                reasons.push("Tracking parameters (UTM/ref/etc.)".to_string());
            }
            if list.iter().any(|b| normalize_url(&b.url).had_trailing_slash) {
                reasons.push("Trailing slash difference".to_string());
            }
        }
        let primary_id = list[0].id;
        result.push(DuplicateGroup {
            normalized_url: norm_url,
            match_type: if all_exact {
                "exact".to_string()
            } else {
                "normalized".to_string()
            },
            difference_reasons: reasons,
            bookmarks: list,
            primary_bookmark_id: primary_id,
        });
    }

    Ok(result)
}

fn compute_summary(db: &crate::db::DbManager) -> AppResult<AuditSummary> {
    let (total, healthy, dead, server_err, dns_err, timeout, unreachable, unchecked) =
        db.with_db(|conn| {
            let total: usize = conn.query_row(
                "SELECT COUNT(*) FROM bookmarks WHERE deleted_at IS NULL",
                [],
                |r| r.get(0),
            )?;
            let count_status = |st: &str| -> usize {
                conn.query_row(
                    "SELECT COUNT(*) FROM bookmarks WHERE deleted_at IS NULL AND health_status = ?1",
                    [st],
                    |r| r.get(0),
                )
                .unwrap_or(0)
            };
            let unchecked: usize = conn
                .query_row(
                    "SELECT COUNT(*) FROM bookmarks WHERE deleted_at IS NULL AND health_status IS NULL",
                    [],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            Ok((
                total,
                count_status("ok"),
                count_status("dead"),
                count_status("server_error"),
                count_status("dns_error"),
                count_status("timeout"),
                count_status("unreachable"),
                unchecked,
            ))
        })?;

    let dup_groups = compute_duplicates(db)?;
    let mut exact_dups = 0usize;
    let mut norm_dups = 0usize;
    for g in &dup_groups {
        let extra = g.bookmarks.len().saturating_sub(1);
        if g.match_type == "exact" {
            exact_dups += extra;
        } else {
            norm_dups += extra;
        }
    }

    Ok(AuditSummary {
        total_bookmarks: total,
        healthy_count: healthy,
        dead_count: dead,
        server_error_count: server_err,
        dns_error_count: dns_err,
        timeout_count: timeout,
        unreachable_count: unreachable,
        unchecked_count: unchecked,
        exact_duplicates_count: exact_dups,
        normalized_duplicates_count: norm_dups,
        duplicate_group_count: dup_groups.len(),
    })
}

#[tauri::command]
pub fn auditor_get_summary(state: State<'_, AppState>) -> AppResult<AuditSummary> {
    state.password.check_auth(&state.db)?;
    compute_summary(&state.db)
}

#[tauri::command]
pub fn auditor_get_duplicates(state: State<'_, AppState>) -> AppResult<Vec<DuplicateGroup>> {
    state.password.check_auth(&state.db)?;
    compute_duplicates(&state.db)
}

#[tauri::command]
pub fn auditor_merge_duplicates(
    app: AppHandle,
    state: State<'_, AppState>,
    primary_id: i64,
    duplicate_ids: Vec<i64>,
    move_to_trash: Option<bool>,
) -> AppResult<bool> {
    state.password.check_auth(&state.db)?;
    let trash = move_to_trash.unwrap_or(true);
    state.db.with_db(|conn| {
        let tx = conn.unchecked_transaction()?;
        for dup_id in &duplicate_ids {
            if *dup_id == primary_id {
                continue;
            }
            tx.execute(
                "INSERT OR IGNORE INTO bookmark_tags (bookmark_id, tag_id)
                 SELECT ?1, tag_id FROM bookmark_tags WHERE bookmark_id = ?2",
                params![primary_id, dup_id],
            )?;
            tx.execute(
                "INSERT OR IGNORE INTO bookmark_collections (bookmark_id, collection_id)
                 SELECT ?1, collection_id FROM bookmark_collections WHERE bookmark_id = ?2",
                params![primary_id, dup_id],
            )?;
            if trash {
                tx.execute(
                    "UPDATE bookmarks SET deleted_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
                    [dup_id],
                )?;
            } else {
                tx.execute("DELETE FROM bookmarks WHERE id = ?1", [dup_id])?;
            }
        }
        tx.commit()?;
        Ok(())
    })?;
    let _ = app.emit("auditor:updated", ());
    let _ = app.emit("bookmarks:updated", ());
    Ok(true)
}
