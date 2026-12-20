use rusqlite::params;
use tauri::{AppHandle, Emitter, State};

use crate::error::{AppError, AppResult};
use crate::models::Collection;
use crate::state::AppState;

#[tauri::command]
pub fn collections_get_all(state: State<'_, AppState>) -> AppResult<Vec<Collection>> {
    state.password.check_auth(&state.db)?;
    state.db.with_db(|conn| {
        let mut stmt = conn.prepare(
            "SELECT c.id, c.name, c.description, c.deleted_at, c.created_at, c.updated_at,
                    COUNT(CASE WHEN b.deleted_at IS NULL THEN bc.bookmark_id END) as bookmark_count
             FROM collections c
             LEFT JOIN bookmark_collections bc ON c.id = bc.collection_id
             LEFT JOIN bookmarks b ON bc.bookmark_id = b.id
             WHERE c.deleted_at IS NULL
             GROUP BY c.id
             ORDER BY c.name ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(Collection {
                id: r.get(0)?,
                name: r.get(1)?,
                description: r.get(2)?,
                deleted_at: r.get(3)?,
                created_at: r.get(4)?,
                updated_at: r.get(5)?,
                bookmark_count: Some(r.get(6)?),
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
pub fn collections_get_deleted(state: State<'_, AppState>) -> AppResult<Vec<Collection>> {
    state.password.check_auth(&state.db)?;
    state.db.with_db(|conn| {
        let mut stmt = conn.prepare(
            "SELECT id, name, description, deleted_at, created_at, updated_at
             FROM collections WHERE deleted_at IS NOT NULL ORDER BY deleted_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(Collection {
                id: r.get(0)?,
                name: r.get(1)?,
                description: r.get(2)?,
                deleted_at: r.get(3)?,
                created_at: r.get(4)?,
                updated_at: r.get(5)?,
                bookmark_count: Some(0),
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
pub fn collections_create(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    description: Option<String>,
) -> AppResult<Collection> {
    state.password.check_auth(&state.db)?;
    let clean = name.trim().to_string();
    if clean.is_empty() {
        return Err(AppError::Message("Collection name cannot be empty".into()));
    }

    let col = state.db.with_db(|conn| {
        conn.execute(
            "INSERT INTO collections (name, description) VALUES (?1, ?2)",
            params![clean, description],
        )?;
        let id = conn.last_insert_rowid();
        conn.query_row(
            "SELECT id, name, description, deleted_at, created_at, updated_at FROM collections WHERE id = ?1",
            [id],
            |r| {
                Ok(Collection {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    description: r.get(2)?,
                    deleted_at: r.get(3)?,
                    created_at: r.get(4)?,
                    updated_at: r.get(5)?,
                    bookmark_count: Some(0),
                })
            },
        )
        .map_err(AppError::from)
    })?;
    let _ = app.emit("collections:updated", ());
    Ok(col)
}

#[tauri::command]
pub fn collections_rename(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    new_name: String,
    description: Option<String>,
) -> AppResult<Collection> {
    state.password.check_auth(&state.db)?;
    let clean = new_name.trim().to_string();
    let col = state.db.with_db(|conn| {
        conn.execute(
            "UPDATE collections SET name = ?1, description = COALESCE(?2, description), updated_at = CURRENT_TIMESTAMP WHERE id = ?3",
            params![clean, description, id],
        )?;
        conn.query_row(
            "SELECT id, name, description, deleted_at, created_at, updated_at FROM collections WHERE id = ?1",
            [id],
            |r| {
                Ok(Collection {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    description: r.get(2)?,
                    deleted_at: r.get(3)?,
                    created_at: r.get(4)?,
                    updated_at: r.get(5)?,
                    bookmark_count: None,
                })
            },
        )
        .map_err(AppError::from)
    })?;
    let _ = app.emit("collections:updated", ());
    Ok(col)
}

#[tauri::command]
pub fn collections_delete(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    delete_bookmarks: Option<bool>,
) -> AppResult<bool> {
    state.password.check_auth(&state.db)?;
    let del_bm = delete_bookmarks.unwrap_or(false);
    state.db.with_db(|conn| {
        let tx = conn.unchecked_transaction()?;
        tx.execute(
            "UPDATE collections SET deleted_at = CURRENT_TIMESTAMP, deleted_with_bookmarks = ?1, updated_at = CURRENT_TIMESTAMP WHERE id = ?2",
            params![if del_bm { 1 } else { 0 }, id],
        )?;
        if del_bm {
            tx.execute(
                "UPDATE bookmarks SET deleted_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP
                 WHERE id IN (SELECT bookmark_id FROM bookmark_collections WHERE collection_id = ?1) AND deleted_at IS NULL",
                [id],
            )?;
        }
        tx.commit()?;
        Ok(())
    })?;
    let _ = app.emit("collections:updated", ());
    if del_bm {
        let _ = app.emit("bookmarks:updated", ());
    }
    Ok(true)
}

#[tauri::command]
pub fn collections_restore(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> AppResult<bool> {
    state.password.check_auth(&state.db)?;
    state.db.with_db(|conn| {
        let del_bm: i64 = conn
            .query_row(
                "SELECT COALESCE(deleted_with_bookmarks, 0) FROM collections WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        conn.execute(
            "UPDATE collections SET deleted_at = NULL, deleted_with_bookmarks = 0, updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
            [id],
        )?;
        if del_bm == 1 {
            conn.execute(
                "UPDATE bookmarks SET deleted_at = NULL, updated_at = CURRENT_TIMESTAMP
                 WHERE id IN (SELECT bookmark_id FROM bookmark_collections WHERE collection_id = ?1)",
                [id],
            )?;
        }
        Ok(())
    })?;
    let _ = app.emit("collections:updated", ());
    let _ = app.emit("bookmarks:updated", ());
    Ok(true)
}

#[tauri::command]
pub fn collections_permanent_delete(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> AppResult<bool> {
    state.password.check_auth(&state.db)?;
    state.db.with_db(|conn| {
        conn.execute("DELETE FROM collections WHERE id = ?1", [id])?;
        Ok(())
    })?;
    let _ = app.emit("collections:updated", ());
    Ok(true)
}

#[tauri::command]
pub fn collections_empty_trash(app: AppHandle, state: State<'_, AppState>) -> AppResult<bool> {
    state.password.check_auth(&state.db)?;
    state.db.with_db(|conn| {
        conn.execute("DELETE FROM collections WHERE deleted_at IS NOT NULL", [])?;
        Ok(())
    })?;
    let _ = app.emit("collections:updated", ());
    Ok(true)
}

#[tauri::command]
pub fn collections_get_for_bookmark(
    state: State<'_, AppState>,
    bookmark_id: i64,
) -> AppResult<Vec<Collection>> {
    state.password.check_auth(&state.db)?;
    state.db.with_db(|conn| {
        let mut stmt = conn.prepare(
            "SELECT c.id, c.name, c.description, c.deleted_at, c.created_at, c.updated_at
             FROM collections c
             JOIN bookmark_collections bc ON c.id = bc.collection_id
             WHERE bc.bookmark_id = ?1 AND c.deleted_at IS NULL
             ORDER BY c.name ASC",
        )?;
        let rows = stmt.query_map([bookmark_id], |r| {
            Ok(Collection {
                id: r.get(0)?,
                name: r.get(1)?,
                description: r.get(2)?,
                deleted_at: r.get(3)?,
                created_at: r.get(4)?,
                updated_at: r.get(5)?,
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
pub fn collections_set_for_bookmark(
    app: AppHandle,
    state: State<'_, AppState>,
    bookmark_id: i64,
    col_names: Vec<String>,
) -> AppResult<Vec<Collection>> {
    state.password.check_auth(&state.db)?;
    state.db.with_db(|conn| {
        let tx = conn.unchecked_transaction()?;
        tx.execute(
            "DELETE FROM bookmark_collections WHERE bookmark_id = ?1",
            [bookmark_id],
        )?;
        for raw in col_names {
            let clean = raw.trim();
            if clean.is_empty() {
                continue;
            }
            let col_id: i64 = match tx
                .query_row(
                    "SELECT id FROM collections WHERE LOWER(name) = LOWER(?1)",
                    [clean],
                    |r| r.get(0),
                )
                .ok()
            {
                Some(id) => id,
                None => {
                    tx.execute("INSERT INTO collections (name) VALUES (?1)", [clean])?;
                    tx.last_insert_rowid()
                }
            };
            tx.execute(
                "INSERT OR IGNORE INTO bookmark_collections (bookmark_id, collection_id) VALUES (?1, ?2)",
                params![bookmark_id, col_id],
            )?;
        }
        tx.commit()?;
        Ok(())
    })?;
    let _ = app.emit("collections:updated", ());
    collections_get_for_bookmark(state, bookmark_id)
}

#[tauri::command]
pub fn collections_bulk_add(
    app: AppHandle,
    state: State<'_, AppState>,
    collection_id: i64,
    bookmark_ids: Vec<i64>,
) -> AppResult<bool> {
    state.password.check_auth(&state.db)?;
    state.db.with_db(|conn| {
        let tx = conn.unchecked_transaction()?;
        for bm_id in bookmark_ids {
            tx.execute(
                "INSERT OR IGNORE INTO bookmark_collections (bookmark_id, collection_id) VALUES (?1, ?2)",
                params![bm_id, collection_id],
            )?;
        }
        tx.commit()?;
        Ok(())
    })?;
    let _ = app.emit("collections:updated", ());
    Ok(true)
}

#[tauri::command]
pub fn collections_get_bookmark_ids(
    state: State<'_, AppState>,
    collection_id: i64,
) -> AppResult<Vec<i64>> {
    state.password.check_auth(&state.db)?;
    state.db.with_db(|conn| {
        let mut stmt = conn.prepare(
            "SELECT bookmark_id FROM bookmark_collections WHERE collection_id = ?1",
        )?;
        let rows = stmt.query_map([collection_id], |r| r.get(0))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    })
}

#[tauri::command]
pub fn collections_refetch(
    _app: AppHandle,
    state: State<'_, AppState>,
    _id: i64,
) -> AppResult<bool> {
    state.password.check_auth(&state.db)?;
    Ok(true)
}
