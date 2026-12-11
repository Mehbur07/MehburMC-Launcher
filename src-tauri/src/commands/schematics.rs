//! Şematikler sayfası (K113): liste, bilgiler/malzemeler, 3D paket, klasör.
//! Dosya yolu hiçbir zaman doğrudan alınmaz: (profil, göreli yol) çözülür.

use launcher_core::CoreError;
use launcher_core::schematic::{self, SchematicDetails, SchematicProfile, list};
use tauri::ipc::Response;
use tauri::{AppHandle, State};

use super::{CmdResult, blocking, open_path};
use crate::state::AppState;

#[tauri::command]
pub async fn list_schematics(state: State<'_, AppState>) -> CmdResult<Vec<SchematicProfile>> {
    let l = state.launcher()?.clone();
    blocking(move || Ok(list::list(&l.instances))).await
}

/// Menüde "Şematikler" görünsün mü (Litematica'lı profil var mı).
#[tauri::command]
pub async fn schematics_available(state: State<'_, AppState>) -> CmdResult<bool> {
    let l = state.launcher()?.clone();
    blocking(move || Ok(list::any_available(&l.instances))).await
}

#[tauri::command]
pub async fn schematic_details(
    state: State<'_, AppState>,
    instance_id: String,
    path: String,
    lang: String,
) -> CmdResult<SchematicDetails> {
    let l = state.launcher()?.clone();
    blocking(move || schematic::details(&l.instances, &instance_id, &path, &lang)).await
}

/// 3D önizleme paketi (ham bayt); oyun jar'ı yoksa boş gövde.
#[tauri::command]
pub async fn schematic_mesh(
    state: State<'_, AppState>,
    instance_id: String,
    path: String,
) -> CmdResult<Response> {
    let l = state.launcher()?.clone();
    let bytes = blocking(move || schematic::mesh(&l.instances, &instance_id, &path)).await?;
    Ok(Response::new(bytes.unwrap_or_default()))
}

/// Profilin `schematics/` klasörünü açar; yoksa oluşturmaz.
#[tauri::command]
pub fn open_schematics_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
) -> CmdResult<()> {
    let l = state.launcher()?;
    let dir = l.instances.dir(&instance_id)?.join(list::DIR);
    if !dir.is_dir() {
        return Err(CoreError::io(&dir, std::io::Error::from(std::io::ErrorKind::NotFound)).into());
    }
    open_path(&app, &dir)
}
