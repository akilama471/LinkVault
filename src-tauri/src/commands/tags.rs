use rusqlite::params;
use tauri::{AppHandle, Emitter, State};

use crate::error::{AppError, AppResult};
use crate::models::Tag;
use crate::state::AppState;

#[tauri::command]
pub fn tags_get_all(state: State<'_, AppState>) -> AppResult<Vec<Tag>> {
    state.password.check_auth(&state.db)?;
    state.db.with_db(|conn| {
        let mut stmt = conn.prepare(
            "SELECT t.id, t.name, t.created_at, t.updated_at,
                    COUNT(CASE WHEN b.deleted_at IS NULL THEN bt.bookmark_id END) as bookmark_count
             FROM tags t
             LEFT JOIN bookmark_tags bt ON t.id = bt.tag_id
             LEFT JOIN bookmarks b ON bt.bookmark_id = b.id
             GROUP BY t.id
             ORDER BY t.name ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(Tag {
                id: r.get(0)?,
                name: r.get(1)?,
                created_at: r.get(2)?,
                updated_at: r.get(3)?,
                bookmark_count: Some(r.get(4)?),
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    })
}

#[tauri::command]
pub fn tags_create(app: AppHandle, state: State<'_, AppState>, name: String) -> AppResult<Tag> {
    state.password.check_auth(&state.db)?;
    let clean = name.trim().to_string();
    if clean.is_empty() {
        return Err(AppError::Message("Tag name cannot be empty".into()));
    }

    let tag = state.db.with_db(|conn| {
        if let Some(existing) = conn
            .query_row(
                "SELECT id, name, created_at, updated_at FROM tags WHERE LOWER(name) = LOWER(?1)",
                [&clean],
                |r| {
                    Ok(Tag {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        created_at: r.get(2)?,
                        updated_at: r.get(3)?,
                        bookmark_count: Some(0),
                    })
                },
            )
            .ok()
        {
            return Ok(existing);
        }

        conn.execute("INSERT INTO tags (name) VALUES (?1)", [&clean])?;
        let id = conn.last_insert_rowid();
        conn.query_row(
            "SELECT id, name, created_at, updated_at FROM tags WHERE id = ?1",
            [id],
            |r| {
                Ok(Tag {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    created_at: r.get(2)?,
                    updated_at: r.get(3)?,
                    bookmark_count: Some(0),
                })
            },
        )
        .map_err(AppError::from)
    })?;
    let _ = app.emit("tags:updated", ());
    Ok(tag)
}

#[tauri::command]
pub fn tags_rename(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    new_name: String,
) -> AppResult<Tag> {
    state.password.check_auth(&state.db)?;
    let clean = new_name.trim().to_string();
    let tag = state.db.with_db(|conn| {
        conn.execute(
            "UPDATE tags SET name = ?1, updated_at = CURRENT_TIMESTAMP WHERE id = ?2",
            params![clean, id],
        )?;
        conn.query_row(
            "SELECT id, name, created_at, updated_at FROM tags WHERE id = ?1",
            [id],
            |r| {
                Ok(Tag {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    created_at: r.get(2)?,
                    updated_at: r.get(3)?,
                    bookmark_count: None,
                })
            },
        )
        .map_err(AppError::from)
    })?;
    let _ = app.emit("tags:updated", ());
    Ok(tag)
}

#[tauri::command]
pub fn tags_delete(app: AppHandle, state: State<'_, AppState>, id: i64) -> AppResult<bool> {
    state.password.check_auth(&state.db)?;
    state.db.with_db(|conn| {
        conn.execute("DELETE FROM tags WHERE id = ?1", [id])?;
        Ok(())
    })?;
    let _ = app.emit("tags:updated", ());
    Ok(true)
}

#[tauri::command]
pub fn tags_get_for_bookmark(state: State<'_, AppState>, bookmark_id: i64) -> AppResult<Vec<Tag>> {
    state.password.check_auth(&state.db)?;
    state.db.with_db(|conn| {
        let mut stmt = conn.prepare(
            "SELECT t.id, t.name, t.created_at, t.updated_at
             FROM tags t
             JOIN bookmark_tags bt ON t.id = bt.tag_id
             WHERE bt.bookmark_id = ?1
             ORDER BY t.name ASC",
        )?;
        let rows = stmt.query_map([bookmark_id], |r| {
            Ok(Tag {
                id: r.get(0)?,
                name: r.get(1)?,
                created_at: r.get(2)?,
                updated_at: r.get(3)?,
                bookmark_count: None,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    })
}

#[tauri::command]
pub fn tags_set_for_bookmark(
    app: AppHandle,
    state: State<'_, AppState>,
    bookmark_id: i64,
    tag_names: Vec<String>,
) -> AppResult<Vec<Tag>> {
    state.password.check_auth(&state.db)?;
    state.db.with_db(|conn| {
        let tx = conn.unchecked_transaction()?;
        tx.execute(
            "DELETE FROM bookmark_tags WHERE bookmark_id = ?1",
            [bookmark_id],
        )?;
        for raw in tag_names {
            let clean = raw.trim();
            if clean.is_empty() {
                continue;
            }
            let tag_id: i64 = match tx
                .query_row(
                    "SELECT id FROM tags WHERE LOWER(name) = LOWER(?1)",
                    [clean],
                    |r| r.get(0),
                )
                .ok()
            {
                Some(id) => id,
                None => {
                    tx.execute("INSERT INTO tags (name) VALUES (?1)", [clean])?;
                    tx.last_insert_rowid()
                }
            };
            tx.execute(
                "INSERT OR IGNORE INTO bookmark_tags (bookmark_id, tag_id) VALUES (?1, ?2)",
                params![bookmark_id, tag_id],
            )?;
        }
        tx.commit()?;
        Ok(())
    })?;
    let _ = app.emit("tags:updated", ());
    let _ = app.emit("bookmarks:updated", ());
    tags_get_for_bookmark(state, bookmark_id)
}

#[tauri::command]
pub fn tags_bulk_add(
    app: AppHandle,
    state: State<'_, AppState>,
    bookmark_ids: Vec<i64>,
    tag_names: Vec<String>,
) -> AppResult<bool> {
    state.password.check_auth(&state.db)?;
    state.db.with_db(|conn| {
        let tx = conn.unchecked_transaction()?;
        for raw in &tag_names {
            let clean = raw.trim();
            if clean.is_empty() {
                continue;
            }
            let tag_id: i64 = match tx
                .query_row(
                    "SELECT id FROM tags WHERE LOWER(name) = LOWER(?1)",
                    [clean],
                    |r| r.get(0),
                )
                .ok()
            {
                Some(id) => id,
                None => {
                    tx.execute("INSERT INTO tags (name) VALUES (?1)", [clean])?;
                    tx.last_insert_rowid()
                }
            };
            for &bm_id in &bookmark_ids {
                tx.execute(
                    "INSERT OR IGNORE INTO bookmark_tags (bookmark_id, tag_id) VALUES (?1, ?2)",
                    params![bm_id, tag_id],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    })?;
    let _ = app.emit("tags:updated", ());
    let _ = app.emit("bookmarks:updated", ());
    Ok(true)
}

#[tauri::command]
pub fn tags_bulk_remove(
    app: AppHandle,
    state: State<'_, AppState>,
    bookmark_ids: Vec<i64>,
    tag_ids: Vec<i64>,
) -> AppResult<bool> {
    state.password.check_auth(&state.db)?;
    state.db.with_db(|conn| {
        let tx = conn.unchecked_transaction()?;
        for &bm_id in &bookmark_ids {
            for &t_id in &tag_ids {
                tx.execute(
                    "DELETE FROM bookmark_tags WHERE bookmark_id = ?1 AND tag_id = ?2",
                    params![bm_id, t_id],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    })?;
    let _ = app.emit("tags:updated", ());
    Ok(true)
}

#[tauri::command]
pub fn tags_get_bookmark_ids(state: State<'_, AppState>, tag_id: i64) -> AppResult<Vec<i64>> {
    state.password.check_auth(&state.db)?;
    state.db.with_db(|conn| {
        let mut stmt = conn.prepare(
            "SELECT bookmark_id FROM bookmark_tags WHERE tag_id = ?1",
        )?;
        let rows = stmt.query_map([tag_id], |r| r.get(0))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    })
}
