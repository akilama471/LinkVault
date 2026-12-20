use tauri::State;

use crate::error::AppResult;
use crate::models::{DatabaseOptimizationResult, DatabaseStorageStats};
use crate::state::AppState;

#[tauri::command]
pub fn database_get_stats(state: State<'_, AppState>) -> AppResult<DatabaseStorageStats> {
    state.password.check_auth(&state.db)?;
    state.db.get_storage_stats()
}

#[tauri::command]
pub fn database_optimize(state: State<'_, AppState>) -> AppResult<DatabaseOptimizationResult> {
    state.password.check_auth(&state.db)?;
    state.db.optimize_database()
}
