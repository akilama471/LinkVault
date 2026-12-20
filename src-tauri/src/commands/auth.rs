use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

use crate::error::AppResult;
use crate::state::AppState;

#[tauri::command]
pub fn auth_has_password(state: State<'_, AppState>) -> bool {
    state.password.has_password_set(&state.db)
}

#[tauri::command]
pub fn auth_set_password(state: State<'_, AppState>, password: String) -> AppResult<bool> {
    state.password.set_password(&state.db, &password)
}

#[tauri::command]
pub fn auth_remove_password(state: State<'_, AppState>) -> AppResult<bool> {
    state.password.remove_password(&state.db)
}

#[tauri::command]
pub fn auth_verify_password(
    app: AppHandle,
    state: State<'_, AppState>,
    password: String,
) -> AppResult<bool> {
    let ok = state.password.verify_password(&state.db, &password)?;
    if ok {
        let _ = app.emit("auth:unlocked", ());
        state.enrichment.start_job(
            app,
            Arc::clone(&state.db),
            Arc::clone(&state.password),
            Arc::clone(&state.assets),
            Arc::clone(&state.metadata),
        );
    }
    Ok(ok)
}

#[tauri::command]
pub fn auth_lock(state: State<'_, AppState>) -> AppResult<()> {
    state.enrichment.stop();
    state.password.lock(&state.db)
}
