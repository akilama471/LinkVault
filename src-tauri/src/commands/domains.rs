use rusqlite::params;
use tauri::{AppHandle, Emitter, State};

use crate::error::{AppError, AppResult};
use crate::models::Domain;
use crate::state::AppState;

#[tauri::command]
pub fn domains_get_all(state: State<'_, AppState>) -> AppResult<Vec<Domain>> {
    state.password.check_auth(&state.db)?;
    state.db.with_db(|conn| {
        let mut stmt = conn.prepare(
            "SELECT id, domain, display_name, favicon_path, created_at, updated_at FROM domains ORDER BY domain ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(Domain {
                id: r.get(0)?,
                domain: r.get(1)?,
                display_name: r.get(2)?,
                favicon_path: r.get(3)?,
                created_at: r.get(4)?,
                updated_at: r.get(5)?,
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
pub fn domains_rename(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    new_name: String,
) -> AppResult<Domain> {
    state.password.check_auth(&state.db)?;
    let dom = state.db.with_db(|conn| {
        conn.execute(
            "UPDATE domains SET display_name = ?1, updated_at = CURRENT_TIMESTAMP WHERE id = ?2",
            params![new_name.trim(), id],
        )?;
        conn.query_row(
            "SELECT id, domain, display_name, favicon_path, created_at, updated_at FROM domains WHERE id = ?1",
            [id],
            |r| {
                Ok(Domain {
                    id: r.get(0)?,
                    domain: r.get(1)?,
                    display_name: r.get(2)?,
                    favicon_path: r.get(3)?,
                    created_at: r.get(4)?,
                    updated_at: r.get(5)?,
                })
            },
        )
        .map_err(|_| AppError::Message("Domain not found".into()))
    })?;
    let _ = app.emit("domains:updated", ());
    Ok(dom)
}

#[tauri::command]
pub fn domains_delete(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    delete_bookmarks: bool,
) -> AppResult<bool> {
    state.password.check_auth(&state.db)?;
    let fav_path: Option<String> = state.db.with_db(|conn| {
        let fav: Option<String> = conn
            .query_row(
                "SELECT favicon_path FROM domains WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .ok()
            .flatten();
        if delete_bookmarks {
            conn.execute(
                "UPDATE bookmarks SET deleted_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP WHERE domain_id = ?1 AND deleted_at IS NULL",
                [id],
            )?;
        }
        conn.execute("DELETE FROM domains WHERE id = ?1", [id])?;
        Ok(fav)
    })?;

    if let Some(f) = fav_path {
        state.assets.delete_asset_if_unreferenced(&state.db, &f);
    }
    let _ = app.emit("domains:updated", ());
    if delete_bookmarks {
        let _ = app.emit("bookmarks:updated", ());
    }
    Ok(true)
}

#[tauri::command]
pub async fn domains_refetch(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> AppResult<Domain> {
    state.password.check_auth(&state.db)?;
    let dom = state.db.with_db(|conn| {
        conn.query_row(
            "SELECT id, domain, display_name, favicon_path, created_at, updated_at FROM domains WHERE id = ?1",
            [id],
            |r| {
                Ok(Domain {
                    id: r.get(0)?,
                    domain: r.get(1)?,
                    display_name: r.get(2)?,
                    favicon_path: r.get(3)?,
                    created_at: r.get(4)?,
                    updated_at: r.get(5)?,
                })
            },
        )
        .map_err(|_| AppError::Message("Domain not found".into()))
    })?;

    let favicon_url = format!("https://www.google.com/s2/favicons?domain={}&sz=64", dom.domain);
    if let Some(new_fav) = state
        .assets
        .download_image(&favicon_url, "fav", None)
        .await
    {
        state.db.with_db(|conn| {
            conn.execute(
                "UPDATE domains SET favicon_path = ?1, updated_at = CURRENT_TIMESTAMP WHERE id = ?2",
                params![new_fav, id],
            )?;
            Ok(())
        })?;
        if let Some(old_fav) = dom.favicon_path {
            state.assets.delete_asset_if_unreferenced(&state.db, &old_fav);
        }
    }

    let updated = state.db.with_db(|conn| {
        conn.query_row(
            "SELECT id, domain, display_name, favicon_path, created_at, updated_at FROM domains WHERE id = ?1",
            [id],
            |r| {
                Ok(Domain {
                    id: r.get(0)?,
                    domain: r.get(1)?,
                    display_name: r.get(2)?,
                    favicon_path: r.get(3)?,
                    created_at: r.get(4)?,
                    updated_at: r.get(5)?,
                })
            },
        )
        .map_err(AppError::from)
    })?;

    let _ = app.emit("domains:updated", ());
    Ok(updated)
}
