use tauri::State;

use crate::error::AppResult;
use crate::services::enrichment::JobLog;
use crate::state::AppState;

#[tauri::command]
pub fn jobs_get_enrichment_logs(state: State<'_, AppState>) -> AppResult<Vec<JobLog>> {
    state.password.check_auth(&state.db)?;
    Ok(state.enrichment.get_logs())
}
