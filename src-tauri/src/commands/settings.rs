use tauri::{AppHandle, Emitter, State};

use crate::error::AppResult;
use crate::state::AppState;

fn get_bool_setting(state: &AppState, key: &str, default_val: bool) -> AppResult<bool> {
    state.password.check_auth(&state.db)?;
    state.db.with_db(|conn| {
        let val: Option<String> = conn
            .query_row(
                "SELECT value FROM application_settings WHERE key = ?1",
                [key],
                |r| r.get(0),
            )
            .ok();
        Ok(val
            .map(|v| v == "true" || v == "1")
            .unwrap_or(default_val))
    })
}

fn set_bool_setting(state: &AppState, key: &str, val: bool) -> AppResult<()> {
    state.password.check_auth(&state.db)?;
    state.db.with_db(|conn| {
        conn.execute(
            "INSERT INTO application_settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            rusqlite::params![key, if val { "true" } else { "false" }],
        )?;
        Ok(())
    })
}

#[tauri::command]
pub fn settings_get_show_hidden_bookmarks(state: State<'_, AppState>) -> AppResult<bool> {
    get_bool_setting(&state, "show_hidden_bookmarks", false)
}

#[tauri::command]
pub fn settings_set_show_hidden_bookmarks(
    app: AppHandle,
    state: State<'_, AppState>,
    show: bool,
) -> AppResult<bool> {
    set_bool_setting(&state, "show_hidden_bookmarks", show)?;
    let _ = app.emit("settings:show-hidden-updated", show);
    Ok(show)
}

#[tauri::command]
pub fn settings_get_spa_fallback(state: State<'_, AppState>) -> AppResult<bool> {
    get_bool_setting(&state, "spa_fallback", false)
}

#[tauri::command]
pub fn settings_set_spa_fallback(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> AppResult<bool> {
    set_bool_setting(&state, "spa_fallback", enabled)?;
    let _ = app.emit("settings:spa-fallback-updated", enabled);
    Ok(enabled)
}
