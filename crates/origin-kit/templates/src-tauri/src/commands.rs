//! The product's IPC surface.
//!
//! Commands resolve state, delegate and translate errors. No logic lives here.

use crate::example::ExampleService;
// origin-kit: if license
use crate::license::{ACTOR, LicenseService, LicenseStatus, Workstation};
// origin-kit: end
use origin_tauri::{CommandError, OriginState};
use tauri::State;

#[tauri::command]
pub async fn example_greeting(state: State<'_, OriginState>) -> Result<String, CommandError> {
    Ok(state
        .application()
        .require::<ExampleService>()?
        .greeting()
        .await?)
}
// origin-kit: if license

/// The license as the settings show it: access, customer, expiry, trial.
#[tauri::command]
pub async fn license_status(state: State<'_, OriginState>) -> Result<LicenseStatus, CommandError> {
    Ok(state.application().require::<LicenseService>()?.status())
}

/// Enters the license key and activates this workstation with it.
#[tauri::command]
pub async fn license_set_key(
    state: State<'_, OriginState>,
    key: String,
) -> Result<LicenseStatus, CommandError> {
    Ok(state
        .application()
        .require::<LicenseService>()?
        .set_key(&key, ACTOR)
        .await?)
}

/// Gives this workstation's seat back and forgets the key.
#[tauri::command]
pub async fn license_remove_key(
    state: State<'_, OriginState>,
) -> Result<LicenseStatus, CommandError> {
    Ok(state
        .application()
        .require::<LicenseService>()?
        .remove_key(ACTOR)
        .await?)
}

/// The license's workstations, fresh from the license server.
#[tauri::command]
pub async fn license_workstations(
    state: State<'_, OriginState>,
) -> Result<Vec<Workstation>, CommandError> {
    Ok(state
        .application()
        .require::<LicenseService>()?
        .workstations()
        .await?)
}

/// Removes another workstation from the license, e.g. the old computer after a move.
#[tauri::command]
pub async fn license_release(
    state: State<'_, OriginState>,
    workstation: String,
) -> Result<Vec<Workstation>, CommandError> {
    Ok(state
        .application()
        .require::<LicenseService>()?
        .release(&workstation, ACTOR)
        .await?)
}
// origin-kit: end
