use tauri::State;

use crate::error::AppResult;
use crate::models::{AssetStorageStats, VacuumResult};
use crate::state::AppState;

#[tauri::command]
pub fn assets_get_storage_stats(state: State<'_, AppState>) -> AppResult<AssetStorageStats> {
    state.password.check_auth(&state.db)?;
    state.assets.get_storage_stats(&state.db)
}

#[tauri::command]
pub fn assets_vacuum(state: State<'_, AppState>) -> AppResult<VacuumResult> {
    state.password.check_auth(&state.db)?;
    state.assets.vacuum(&state.db)
}
