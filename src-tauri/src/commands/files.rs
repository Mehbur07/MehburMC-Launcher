use launcher_core::instance::backups::{WorldBackup, WorldEntry};
use launcher_core::instance::files::{self, FileEntry, Folder};
use launcher_core::instance::mod_groups::ModGroup;
use tauri::{AppHandle, Manager, State};

use super::{CmdResult, blocking};
use crate::state::AppState;

#[tauri::command]
pub async fn list_instance_files(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    folder: Folder,
) -> CmdResult<Vec<FileEntry>> {
    let l = state.launcher()?.clone();
    if folder == Folder::Screenshots {
        // Thumbnails are served through the asset protocol; scope it to this
        // instance's screenshots only.
        let dir = files::folder_path(&l.instances, &id, Folder::Screenshots)?;
        let _ = app.asset_protocol_scope().allow_directory(&dir, false);
    }
    blocking(move || files::list(&l.instances, &id, folder)).await
}

/// Absolute path of an instance folder (for thumbnails via `convertFileSrc`).
#[tauri::command]
pub fn instance_folder_path(
    state: State<'_, AppState>,
    id: String,
    folder: Folder,
) -> CmdResult<String> {
    let l = state.launcher()?;
    l.instances.get(&id)?;
    Ok(files::folder_path(&l.instances, &id, folder)?
        .display()
        .to_string())
}

#[tauri::command]
pub fn toggle_instance_file(
    state: State<'_, AppState>,
    id: String,
    folder: Folder,
    name: String,
) -> CmdResult<FileEntry> {
    Ok(state.launcher()?.toggle_instance_file(&id, folder, &name)?)
}

/// Turns several content files on or off at once (Mod Toggle page).
#[tauri::command]
pub async fn set_content_enabled(
    state: State<'_, AppState>,
    id: String,
    folder: Folder,
    names: Vec<String>,
    enabled: bool,
) -> CmdResult<u32> {
    let l = state.launcher()?.clone();
    blocking(move || l.set_content_enabled(&id, folder, &names, enabled)).await
}

/// Mod groups of an instance (K91).
#[tauri::command]
pub async fn mod_groups(state: State<'_, AppState>, id: String) -> CmdResult<Vec<ModGroup>> {
    let l = state.launcher()?.clone();
    blocking(move || l.mod_groups(&id)).await
}

#[tauri::command]
pub async fn save_mod_groups(
    state: State<'_, AppState>,
    id: String,
    groups: Vec<ModGroup>,
) -> CmdResult<Vec<ModGroup>> {
    let l = state.launcher()?.clone();
    blocking(move || l.save_mod_groups(&id, groups)).await
}

#[tauri::command]
pub async fn delete_instance_file(
    state: State<'_, AppState>,
    id: String,
    folder: Folder,
    name: String,
) -> CmdResult<()> {
    let l = state.launcher()?.clone();
    blocking(move || l.delete_instance_file(&id, folder, &name)).await
}

#[tauri::command]
pub async fn read_instance_log(
    state: State<'_, AppState>,
    id: String,
    folder: Folder,
    name: String,
) -> CmdResult<String> {
    let l = state.launcher()?.clone();
    blocking(move || files::read_text(&l.instances, &id, folder, &name)).await
}

/// Worlds of an instance with their backups (K114).
#[tauri::command]
pub async fn list_worlds(state: State<'_, AppState>, id: String) -> CmdResult<Vec<WorldEntry>> {
    let l = state.launcher()?.clone();
    blocking(move || l.worlds(&id)).await
}

#[tauri::command]
pub async fn backup_world(
    state: State<'_, AppState>,
    id: String,
    world: String,
) -> CmdResult<WorldBackup> {
    let l = state.launcher()?.clone();
    blocking(move || l.backup_world(&id, &world)).await
}

#[tauri::command]
pub async fn restore_world(
    state: State<'_, AppState>,
    id: String,
    backup: String,
) -> CmdResult<()> {
    let l = state.launcher()?.clone();
    let keep = state.settings().backup_keep;
    blocking(move || l.restore_world(&id, &backup, keep)).await
}

#[tauri::command]
pub async fn delete_world(
    state: State<'_, AppState>,
    id: String,
    world: String,
    backup_first: bool,
) -> CmdResult<()> {
    let l = state.launcher()?.clone();
    blocking(move || l.delete_world(&id, &world, backup_first)).await
}

#[tauri::command]
pub async fn delete_backup(
    state: State<'_, AppState>,
    id: String,
    backup: String,
) -> CmdResult<()> {
    let l = state.launcher()?.clone();
    blocking(move || l.delete_backup(&id, &backup)).await
}
