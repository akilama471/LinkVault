use rusqlite::{params, Row};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};
use url::Url;

static LAST_PURGE_EPOCH: AtomicI64 = AtomicI64::new(0);

use crate::error::{AppError, AppResult};
use crate::models::Bookmark;
use crate::state::AppState;
use crate::utils::search::sanitize_fts_query;

pub fn row_to_bookmark(row: &Row<'_>) -> rusqlite::Result<Bookmark> {
    Ok(Bookmark {
        id: row.get("id")?,
        url: row.get("url")?,
        title: row.get("title")?,
        description: row.get("description")?,
        domain_id: row.get("domain_id")?,
        thumbnail_path: row.get("thumbnail_path")?,
        preview_path: row.get("preview_path")?,
        is_favorite: row.get::<_, i64>("is_favorite")? == 1,
        is_important: row.get::<_, i64>("is_important")? == 1,
        notes: row.get("notes")?,
        hide_mode: row.get::<_, Option<i64>>("hide_mode")?.unwrap_or(0),
        deleted_at: row.get("deleted_at")?,
        http_status: row.get("http_status")?,
        health_status: row.get("health_status")?,
        health_error: row.get("health_error")?,
        last_checked_at: row.get("last_checked_at")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

fn find_bookmark_by_id(conn: &rusqlite::Connection, id: i64) -> AppResult<Bookmark> {
    let mut stmt = conn.prepare("SELECT * FROM bookmarks WHERE id = ?1")?;
    stmt.query_row([id], row_to_bookmark)
        .map_err(|_| AppError::Message(format!("Bookmark with id {id} not found")))
}

fn purge_expired(state: &AppState) {
    let now = chrono::Utc::now().timestamp();
    let last = LAST_PURGE_EPOCH.load(Ordering::Relaxed);
    if now - last < 300 {
        return;
    }
    if LAST_PURGE_EPOCH
        .compare_exchange(last, now, Ordering::SeqCst, Ordering::Relaxed)
        .is_err()
    {
        return;
    }

    let _ = state.db.with_db(|conn| {
        let mut stmt = conn.prepare(
            "SELECT id, thumbnail_path, preview_path FROM bookmarks WHERE deleted_at IS NOT NULL AND deleted_at <= datetime('now', '-30 days')",
        )?;
        let rows: Vec<(i64, Option<String>, Option<String>)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .filter_map(|r| r.ok())
            .collect();

        for (id, thumb, prev) in rows {
            let _ = conn.execute("DELETE FROM bookmarks WHERE id = ?1", [id]);
            if let Some(t) = thumb {
                state.assets.delete_asset_if_unreferenced(&state.db, &t);
            }
            if let Some(p) = prev {
                state.assets.delete_asset_if_unreferenced(&state.db, &p);
            }
        }
        Ok(())
    });
}

#[tauri::command]
pub async fn bookmarks_add(
    app: AppHandle,
    state: State<'_, AppState>,
    url: String,
) -> AppResult<Bookmark> {
    state.password.check_auth(&state.db)?;
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err(AppError::Message(
            "Invalid URL: Must start with http:// or https://".into(),
        ));
    }
    let parsed = Url::parse(&url).map_err(|_| AppError::Message("Invalid URL format".into()))?;
    let domain_name = parsed
        .host_str()
        .ok_or_else(|| AppError::Message("Invalid URL host".into()))?
        .to_string();

    let alt_url = if url.ends_with('/') {
        url[..url.len() - 1].to_string()
    } else {
        format!("{url}/")
    };

    let created = state.db.with_db(|conn| {
        let existing: Option<(i64, Option<String>)> = conn
            .query_row(
                "SELECT id, deleted_at FROM bookmarks WHERE url = ?1 OR url = ?2 LIMIT 1",
                params![url, alt_url],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok();

        if let Some((eid, del)) = existing {
            if del.is_some() {
                conn.execute("DELETE FROM bookmarks WHERE id = ?1", [eid])?;
            } else {
                return Err(AppError::Message("Bookmark already exists".into()));
            }
        }

        let domain_id: i64 = match conn
            .query_row(
                "SELECT id FROM domains WHERE domain = ?1",
                [&domain_name],
                |r| r.get(0),
            )
            .ok()
        {
            Some(id) => id,
            None => {
                conn.execute("INSERT INTO domains (domain) VALUES (?1)", [&domain_name])?;
                conn.last_insert_rowid()
            }
        };

        conn.execute(
            "INSERT INTO bookmarks (url, title, description, domain_id, thumbnail_path, preview_path) VALUES (?1, ?2, NULL, ?3, 'pending', NULL)",
            params![url, domain_name, domain_id],
        )?;
        let new_id = conn.last_insert_rowid();
        find_bookmark_by_id(conn, new_id)
    })?;

    let _ = app.emit("bookmarks:updated", ());
    state.enrichment.start_job(
        app,
        Arc::clone(&state.db),
        Arc::clone(&state.password),
        Arc::clone(&state.assets),
        Arc::clone(&state.metadata),
    );

    Ok(created)
}

#[tauri::command]
pub fn bookmarks_get_all(
    state: State<'_, AppState>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> AppResult<Vec<Bookmark>> {
    state.password.check_auth(&state.db)?;
    purge_expired(&state);
    state.db.with_db(|conn| {
        let mut out = Vec::new();
        if let Some(lim) = limit {
            let off = offset.unwrap_or(0).max(0);
            let mut stmt = conn.prepare(
                "SELECT * FROM bookmarks WHERE deleted_at IS NULL ORDER BY created_at DESC, id DESC LIMIT ?1 OFFSET ?2",
            )?;
            let rows = stmt.query_map(params![lim.max(1), off], row_to_bookmark)?;
            for r in rows {
                out.push(r?);
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT * FROM bookmarks WHERE deleted_at IS NULL ORDER BY created_at DESC, id DESC",
            )?;
            let rows = stmt.query_map([], row_to_bookmark)?;
            for r in rows {
                out.push(r?);
            }
        }
        Ok(out)
    })
}

#[tauri::command]
pub fn bookmarks_get_deleted(state: State<'_, AppState>) -> AppResult<Vec<Bookmark>> {
    state.password.check_auth(&state.db)?;
    purge_expired(&state);
    state.db.with_db(|conn| {
        let mut stmt = conn.prepare(
            "SELECT * FROM bookmarks WHERE deleted_at IS NOT NULL ORDER BY deleted_at DESC",
        )?;
        let rows = stmt.query_map([], row_to_bookmark)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    })
}

#[tauri::command]
pub fn bookmarks_search(state: State<'_, AppState>, query: String) -> AppResult<Vec<Bookmark>> {
    state.password.check_auth(&state.db)?;
    let fts_query = sanitize_fts_query(&query);
    if fts_query.is_empty() {
        return bookmarks_get_all(state, None, None);
    }

    state.db.with_db(|conn| {
        let mut stmt = conn.prepare(
            "SELECT b.* FROM bookmarks b
             JOIN bookmarks_fts fts ON b.id = fts.rowid
             WHERE bookmarks_fts MATCH ?1 AND b.deleted_at IS NULL
             ORDER BY bm25(bookmarks_fts), b.created_at DESC",
        )?;
        let rows = stmt.query_map([&fts_query], row_to_bookmark);
        match rows {
            Ok(iter) => {
                let mut out = Vec::new();
                for r in iter {
                    out.push(r?);
                }
                Ok(out)
            }
            Err(_) => {
                // Fallback LIKE search if FTS query fails
                let like = format!("%{}%", query.trim());
                let mut stmt2 = conn.prepare(
                    "SELECT * FROM bookmarks
                     WHERE deleted_at IS NULL AND (title LIKE ?1 OR url LIKE ?1 OR description LIKE ?1 OR notes LIKE ?1)
                     ORDER BY created_at DESC",
                )?;
                let rows2 = stmt2.query_map([&like], row_to_bookmark)?;
                let mut out = Vec::new();
                for r in rows2 {
                    out.push(r?);
                }
                Ok(out)
            }
        }
    })
}

#[tauri::command]
pub fn bookmarks_update(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    data: serde_json::Value,
) -> AppResult<Bookmark> {
    state.password.check_auth(&state.db)?;
    let updated = state.db.with_db(|conn| {
        let mut sets: Vec<String> = Vec::new();
        let mut vals: Vec<rusqlite::types::Value> = Vec::new();

        if let Some(obj) = data.as_object() {
            if let Some(raw_url) = obj.get("url").and_then(|v| v.as_str()) {
                let new_url = raw_url.trim();
                if !new_url.starts_with("http://") && !new_url.starts_with("https://") {
                    return Err(AppError::Message(
                        "Invalid URL: Must start with http:// or https://".into(),
                    ));
                }
                let parsed = Url::parse(new_url)
                    .map_err(|_| AppError::Message("Invalid URL format".into()))?;
                let domain_name = parsed
                    .host_str()
                    .ok_or_else(|| AppError::Message("Invalid URL host".into()))?
                    .to_string();

                let duplicate_exists: bool = conn
                    .query_row(
                        "SELECT COUNT(*) FROM bookmarks WHERE url = ?1 AND id != ?2",
                        params![new_url, id],
                        |r| r.get::<_, i64>(0),
                    )
                    .map(|c| c > 0)
                    .unwrap_or(false);
                if duplicate_exists {
                    return Err(AppError::Message("Bookmark with this URL already exists".into()));
                }

                let resolved_domain_id: i64 = match conn
                    .query_row(
                        "SELECT id FROM domains WHERE domain = ?1",
                        [&domain_name],
                        |r| r.get(0),
                    )
                    .ok()
                {
                    Some(did) => did,
                    None => {
                        conn.execute("INSERT INTO domains (domain) VALUES (?1)", [&domain_name])?;
                        conn.last_insert_rowid()
                    }
                };

                sets.push("url = ?".into());
                vals.push(new_url.to_string().into());
                if !obj.contains_key("domain_id") {
                    sets.push("domain_id = ?".into());
                    vals.push(resolved_domain_id.into());
                }
            }
            if let Some(v) = obj.get("title") {
                sets.push("title = ?".into());
                vals.push(v.as_str().map(|s| s.to_string().into()).unwrap_or(rusqlite::types::Value::Null));
            }
            if let Some(v) = obj.get("description") {
                sets.push("description = ?".into());
                vals.push(v.as_str().map(|s| s.to_string().into()).unwrap_or(rusqlite::types::Value::Null));
            }
            if let Some(v) = obj.get("notes") {
                sets.push("notes = ?".into());
                vals.push(v.as_str().map(|s| s.to_string().into()).unwrap_or(rusqlite::types::Value::Null));
            }
            if let Some(v) = obj.get("is_favorite") {
                let flag = v
                    .as_bool()
                    .unwrap_or_else(|| v.as_i64().map(|n| n != 0).unwrap_or(false));
                sets.push("is_favorite = ?".into());
                vals.push((if flag { 1i64 } else { 0i64 }).into());
            }
            if let Some(v) = obj.get("is_important") {
                let flag = v
                    .as_bool()
                    .unwrap_or_else(|| v.as_i64().map(|n| n != 0).unwrap_or(false));
                sets.push("is_important = ?".into());
                vals.push((if flag { 1i64 } else { 0i64 }).into());
            }
            if let Some(v) = obj.get("hide_mode") {
                let hm = v.as_i64().unwrap_or(0);
                sets.push("hide_mode = ?".into());
                vals.push(hm.into());
            }
            if let Some(v) = obj.get("thumbnail_path") {
                sets.push("thumbnail_path = ?".into());
                vals.push(v.as_str().map(|s| s.to_string().into()).unwrap_or(rusqlite::types::Value::Null));
            }
            if let Some(v) = obj.get("preview_path") {
                sets.push("preview_path = ?".into());
                vals.push(v.as_str().map(|s| s.to_string().into()).unwrap_or(rusqlite::types::Value::Null));
            }
            if let Some(v) = obj.get("domain_id") {
                sets.push("domain_id = ?".into());
                vals.push(v.as_i64().map(Into::into).unwrap_or(rusqlite::types::Value::Null));
            }
        }

        if !sets.is_empty() {
            sets.push("updated_at = CURRENT_TIMESTAMP".into());
            vals.push(id.into());
            let sql = format!("UPDATE bookmarks SET {} WHERE id = ?", sets.join(", "));
            let params_refs: Vec<&dyn rusqlite::ToSql> =
                vals.iter().map(|v| v as &dyn rusqlite::ToSql).collect();
            conn.execute(&sql, params_refs.as_slice())?;
        }
        find_bookmark_by_id(conn, id)
    })?;

    let _ = app.emit("bookmarks:updated", ());
    Ok(updated)
}

#[tauri::command]
pub async fn bookmarks_refetch(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> AppResult<Bookmark> {
    state.password.check_auth(&state.db)?;
    let bookmark = state.db.with_db(|conn| find_bookmark_by_id(conn, id))?;
    let spa_enabled = state
        .db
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

    let meta = state
        .metadata
        .extract_metadata(&bookmark.url, spa_enabled)
        .await;

    let mut preview_path = bookmark.preview_path.clone();
    let mut thumb_path = if bookmark.thumbnail_path.as_deref() == Some("pending") {
        None
    } else {
        bookmark.thumbnail_path.clone()
    };

    if let Some(ref img_url) = meta.preview_image_url {
        if let Some(prev) = state
            .assets
            .download_image(img_url, "prev", Some(&bookmark.url))
            .await
        {
            thumb_path = state.assets.generate_thumbnail(&prev);
            preview_path = Some(prev);
        }
    } else if let Some(ref shot) = meta.screenshot_bytes {
        if let Some(prev) = state.assets.save_buffer_as_webp(shot, "prev") {
            thumb_path = state.assets.generate_thumbnail(&prev);
            preview_path = Some(prev);
        }
    }

    let updated_title = if !meta.title.is_empty() {
        Some(meta.title)
    } else {
        bookmark.title.clone()
    };
    let updated_desc = meta.description.or_else(|| bookmark.description.clone());

    let (domain_id, needs_fav): (Option<i64>, bool) = state
        .db
        .with_db(|conn| {
            let existing: Option<(i64, Option<String>)> = conn
                .query_row(
                    "SELECT id, favicon_path FROM domains WHERE domain = ?1",
                    [&meta.domain],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .ok();
            if let Some((did, fav)) = existing {
                Ok((Some(did), fav.is_none()))
            } else {
                conn.execute("INSERT INTO domains (domain) VALUES (?1)", [&meta.domain])?;
                Ok((Some(conn.last_insert_rowid()), true))
            }
        })
        .unwrap_or((bookmark.domain_id, false));

    if needs_fav {
        if let Some(did) = domain_id {
            if let Some(ref fav_url) = meta.favicon_url {
                if let Some(fav_file) = state
                    .assets
                    .download_image(fav_url, "fav", Some(&bookmark.url))
                    .await
                {
                    let _ = state.db.with_db(|conn| {
                        conn.execute(
                            "UPDATE domains SET favicon_path = ?1, updated_at = CURRENT_TIMESTAMP WHERE id = ?2",
                            params![fav_file, did],
                        )?;
                        Ok(())
                    });
                }
            }
        }
    }

    let updated = state.db.with_db(|conn| {
        conn.execute(
            "UPDATE bookmarks SET title = ?1, description = ?2, domain_id = COALESCE(?3, domain_id), preview_path = ?4, thumbnail_path = ?5, updated_at = CURRENT_TIMESTAMP WHERE id = ?6",
            params![updated_title, updated_desc, domain_id, preview_path, thumb_path, id],
        )?;
        find_bookmark_by_id(conn, id)
    })?;

    if let Some(ref old_p) = bookmark.preview_path {
        if Some(old_p) != updated.preview_path.as_ref() {
            state.assets.delete_asset_if_unreferenced(&state.db, old_p);
        }
    }
    if let Some(ref old_t) = bookmark.thumbnail_path {
        if old_t != "pending" && Some(old_t) != updated.thumbnail_path.as_ref() {
            state.assets.delete_asset_if_unreferenced(&state.db, old_t);
        }
    }

    let _ = app.emit("bookmarks:updated", ());
    let _ = app.emit("domains:updated", ());
    Ok(updated)
}

#[tauri::command]
pub fn bookmarks_delete(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> AppResult<bool> {
    state.password.check_auth(&state.db)?;
    state.db.with_db(|conn| {
        conn.execute(
            "UPDATE bookmarks SET deleted_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
            [id],
        )?;
        Ok(())
    })?;
    let _ = app.emit("bookmarks:updated", ());
    Ok(true)
}

#[tauri::command]
pub fn bookmarks_bulk_delete(
    app: AppHandle,
    state: State<'_, AppState>,
    ids: Vec<i64>,
) -> AppResult<bool> {
    state.password.check_auth(&state.db)?;
    state.db.with_db(|conn| {
        let tx = conn.unchecked_transaction()?;
        for id in ids {
            tx.execute(
                "UPDATE bookmarks SET deleted_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
                [id],
            )?;
        }
        tx.commit()?;
        Ok(())
    })?;
    let _ = app.emit("bookmarks:updated", ());
    Ok(true)
}

#[tauri::command]
pub fn bookmarks_bulk_update(
    app: AppHandle,
    state: State<'_, AppState>,
    ids: Vec<i64>,
    data: serde_json::Value,
) -> AppResult<bool> {
    state.password.check_auth(&state.db)?;
    let hide_mode = data.get("hide_mode").and_then(|v| v.as_i64());
    let is_favorite = data.get("is_favorite").and_then(|v| v.as_bool());
    let is_important = data.get("is_important").and_then(|v| v.as_bool());

    state.db.with_db(|conn| {
        let tx = conn.unchecked_transaction()?;
        for id in ids {
            if let Some(hm) = hide_mode {
                tx.execute(
                    "UPDATE bookmarks SET hide_mode = ?1, updated_at = CURRENT_TIMESTAMP WHERE id = ?2",
                    params![hm, id],
                )?;
            }
            if let Some(fav) = is_favorite {
                tx.execute(
                    "UPDATE bookmarks SET is_favorite = ?1, updated_at = CURRENT_TIMESTAMP WHERE id = ?2",
                    params![if fav { 1 } else { 0 }, id],
                )?;
            }
            if let Some(imp) = is_important {
                tx.execute(
                    "UPDATE bookmarks SET is_important = ?1, updated_at = CURRENT_TIMESTAMP WHERE id = ?2",
                    params![if imp { 1 } else { 0 }, id],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    })?;
    let _ = app.emit("bookmarks:updated", ());
    Ok(true)
}

#[tauri::command]
pub fn bookmarks_restore(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> AppResult<bool> {
    state.password.check_auth(&state.db)?;
    state.db.with_db(|conn| {
        conn.execute(
            "UPDATE bookmarks SET deleted_at = NULL, updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
            [id],
        )?;
        Ok(())
    })?;
    let _ = app.emit("bookmarks:updated", ());
    Ok(true)
}

#[tauri::command]
pub fn bookmarks_permanent_delete(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> AppResult<bool> {
    state.password.check_auth(&state.db)?;
    let (thumb, prev) = state.db.with_db(|conn| {
        let row: Option<(Option<String>, Option<String>)> = conn
            .query_row(
                "SELECT thumbnail_path, preview_path FROM bookmarks WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok();
        conn.execute("DELETE FROM bookmarks WHERE id = ?1", [id])?;
        Ok(row.unwrap_or((None, None)))
    })?;

    if let Some(t) = thumb {
        state.assets.delete_asset_if_unreferenced(&state.db, &t);
    }
    if let Some(p) = prev {
        state.assets.delete_asset_if_unreferenced(&state.db, &p);
    }
    let _ = app.emit("bookmarks:updated", ());
    Ok(true)
}

#[tauri::command]
pub fn bookmarks_empty_trash(app: AppHandle, state: State<'_, AppState>) -> AppResult<bool> {
    state.password.check_auth(&state.db)?;
    let deleted_assets: Vec<(Option<String>, Option<String>)> = state.db.with_db(|conn| {
        let mut stmt = conn.prepare(
            "SELECT thumbnail_path, preview_path FROM bookmarks WHERE deleted_at IS NOT NULL",
        )?;
        let list = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .filter_map(|r| r.ok())
            .collect();
        conn.execute("DELETE FROM bookmarks WHERE deleted_at IS NOT NULL", [])?;
        Ok(list)
    })?;

    for (t, p) in deleted_assets {
        if let Some(t) = t {
            state.assets.delete_asset_if_unreferenced(&state.db, &t);
        }
        if let Some(p) = p {
            state.assets.delete_asset_if_unreferenced(&state.db, &p);
        }
    }
    let _ = app.emit("bookmarks:updated", ());
    Ok(true)
}
