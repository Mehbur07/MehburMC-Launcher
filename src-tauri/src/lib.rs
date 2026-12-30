mod bridge;
mod commands;
mod deep_link;
mod game_engine;
mod state;

use std::path::PathBuf;
use tauri::webview::{PermissionKind, PermissionResponse};
use tauri::window::Color;

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::commands::{
    accounts, admin, auth, calls, content, data, dialogs, files, friends, home, instances, library,
    loaders, play, schematics, servers, skins, support, textures, update,
};
use crate::state::AppState;

/// Matches `--mc-bg` so the window never flashes white before the UI paints.
const BACKGROUND: Color = Color(5, 7, 10, 255);

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Masaüstünde durum pencere açılmadan kurulur (taşınabilir mod exe'nin
    // yanındaki dosyaya bakar). Telefonda veri klasörü ancak uygulama
    // başladıktan sonra bilinir, bu yüzden durum `setup` içinde kurulur.
    #[cfg(desktop)]
    let early_state = {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()));
        Some(AppState::init(exe_dir.as_deref()))
    };

    let builder = tauri::Builder::default();
    // Must be registered first: a second launch focuses the existing window.
    #[cfg(desktop)]
    let builder = builder
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            // Brings the window back, also when it was closed for a game (K93).
            play::reopen_window(app);
        }))
        // After single-instance: a second start forwards its mehburmc:// link (K112).
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_updater::Builder::new().build());

    builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(game_engine::init())
        // Voice calls (K86): the microphone is granted without a WebView2
        // prompt (the call UI asks first); everything else keeps the default.
        .on_permission_request(|_, kind| match kind {
            PermissionKind::Microphone => PermissionResponse::Allow,
            _ => PermissionResponse::Default,
        })
        .setup(move |app| {
            #[cfg(desktop)]
            let app_state = early_state.expect("desktop state is built before the app");
            #[cfg(mobile)]
            let app_state = AppState::init_mobile(app.path().app_data_dir().ok());
            // WebView2 data lives inside the data folder, never in %LOCALAPPDATA% (K79).
            if let Some(paths) = &app_state.paths
                && paths.mode() == launcher_core::DataMode::Standard
                && let Ok(legacy) = app.path().app_local_data_dir()
            {
                launcher_core::paths::adopt_legacy_webview(&legacy, &paths.webview_data());
            }
            main_window(
                app.handle(),
                app_state.paths.as_ref().map(|p| p.webview_data()),
            )?;

            if let Some(rx) = app_state.events_rx.lock().expect("events lock").take() {
                tauri::async_runtime::spawn(bridge::forward(app.handle().clone(), rx));
            }
            if let Some(launcher) = app_state.launcher.clone() {
                let names = launcher.clone();
                tauri::async_runtime::spawn(async move { names.sync_account_names().await });
                tauri::async_runtime::spawn(friends::heartbeat_loop(launcher.clone()));
                let playing = launcher.clone();
                tauri::async_runtime::spawn(async move {
                    playing.friends.activity_loop(&playing.activity).await
                });
                tauri::async_runtime::spawn(calls::poll_loop(app.handle().clone(), launcher));
            }
            app.manage(app_state);
            deep_link::setup(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_bootstrap,
            commands::save_settings,
            commands::open_data_dir,
            commands::list_versions,
            commands::list_java,
            commands::save_text_file,
            instances::list_instances,
            instances::create_instance,
            instances::update_instance,
            instances::delete_instance,
            instances::copy_instance,
            instances::reorder_instances,
            instances::select_instance,
            instances::export_instance,
            instances::import_instance,
            instances::open_instance_folder,
            play::launch_instance,
            play::repair_instance,
            play::stop_instance,
            play::list_tasks,
            play::cancel_task,
            play::clear_tasks,
            play::join_server,
            servers::list_favorite_servers,
            servers::add_favorite_server,
            servers::remove_favorite_server,
            servers::reorder_favorite_servers,
            servers::list_game_servers,
            servers::add_game_server,
            servers::remove_game_server,
            servers::ping_server,
            accounts::list_accounts,
            accounts::add_offline_account,
            accounts::remove_account,
            accounts::rename_account,
            accounts::select_account,
            accounts::account_avatars,
            accounts::set_account_avatar,
            accounts::clear_account_avatar,
            files::list_instance_files,
            files::instance_folder_path,
            files::toggle_instance_file,
            files::set_content_enabled,
            files::mod_groups,
            files::save_mod_groups,
            schematics::list_schematics,
            schematics::schematics_available,
            schematics::schematic_details,
            schematics::schematic_mesh,
            schematics::open_schematics_folder,
            files::delete_instance_file,
            files::list_worlds,
            files::backup_world,
            files::restore_world,
            files::delete_world,
            files::delete_backup,
            files::read_instance_log,
            loaders::list_loader_versions,
            loaders::import_optifine,
            loaders::install_shader_support,
            content::search_modrinth,
            content::project_versions,
            content::install_content,
            content::install_performance_mods,
            content::install_missing_mod,
            content::scan_content,
            content::update_content,
            content::transfer_mods,
            content::import_modpack,
            content::install_modrinth_modpack,
            content::content_icon,
            content::open_external,
            friends::friends_status,
            friends::friends_online,
            friends::friends_enable,
            friends::friends_disable,
            friends::friends_list,
            friends::friend_request,
            friends::friend_respond,
            friends::friend_remove,
            friends::friend_block,
            friends::chat_messages,
            friends::chat_send,
            friends::chat_mark_read,
            friends::friend_set_nickname,
            friends::groups_list,
            friends::group_create,
            friends::group_rename,
            friends::group_add_members,
            friends::group_remove_member,
            friends::group_leave,
            friends::group_messages,
            friends::group_send,
            friends::group_mark_read,
            friends::my_shares,
            friends::share_instance,
            friends::unshare_instance,
            friends::friend_shared_lists,
            friends::install_friend_mods,
            skins::list_skins,
            skins::import_skin_file,
            skins::add_skin_bytes,
            skins::list_default_skins,
            skins::update_skin,
            skins::delete_skin,
            skins::assign_skin,
            skins::export_skin,
            textures::community_textures,
            textures::share_texture,
            textures::unshare_texture,
            textures::report_texture,
            library::library_scan_pick,
            library::library_scan_instance,
            library::library_submit,
            library::library_mods,
            library::library_withdraw,
            library::library_report,
            library::library_install,
            auth::auth_status,
            auth::auth_sign_up,
            auth::auth_verify,
            auth::auth_resend,
            auth::auth_request_reset,
            auth::auth_sign_in,
            auth::auth_sign_out,
            auth::auth_create_local,
            auth::auth_google,
            auth::auth_google_cancel,
            admin::admin_library,
            admin::admin_scan_mod,
            admin::admin_review_mod,
            admin::admin_remove_mod,
            admin::admin_reports,
            admin::admin_dismiss_reports,
            admin::admin_hide_texture,
            admin::admin_textures,
            admin::admin_restore_texture,
            admin::admin_find_users,
            admin::admin_all_users,
            admin::admin_ban,
            admin::admin_unban,
            support::support_threads,
            support::support_open,
            support::support_send,
            support::support_messages,
            support::support_mark_read,
            support::support_set_open,
            support::support_unread,
            support::admin_support_threads,
            admin::admin_bans,
            admin::admin_list,
            admin::admin_set_rank,
            admin::admin_private_textures,
            admin::admin_upload_private_texture,
            admin::admin_delete_private_texture,
            admin::admin_texture_grants,
            admin::admin_set_texture_grant,
            auth::sync_private_textures,
            home::list_news,
            home::skinmc_browse,
            home::analyze_crash_report,
            home::open_data_file,
            data::move_data_folder,
            data::default_data_folder,
            data::restart_app,
            update::check_app_update,
            update::install_app_update,
            dialogs::pick_path,
            calls::call_start,
            calls::call_join,
            calls::call_leave,
            calls::call_signal,
            calls::call_ice_config,
            calls::calls_snapshot,
            deep_link::take_deep_link,
        ])
        .build(tauri::generate_context!())
        .expect("error while building MehburMC Launcher")
        .run(|app, event| match event {
            // The window was closed for a running game: keep running without
            // one until the game exits (K93). `app.exit` always has a code.
            tauri::RunEvent::ExitRequested {
                code: None, api, ..
            } if play::window_away() => {
                api.prevent_exit();
            }
            tauri::RunEvent::Exit => friends::go_offline_on_exit(app),
            _ => {}
        });
}

/// Creates the main window: at startup, and again after a game when the
/// launcher closed it for the game (K93).
pub(crate) fn main_window(
    app: &AppHandle,
    data_dir: Option<PathBuf>,
) -> tauri::Result<WebviewWindow> {
    let builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::default());
    // Telefonda pencere her zaman tam ekrandır; boyut/kenarlık ayarları yalnız masaüstünde.
    #[cfg(desktop)]
    let builder = builder
        .title(launcher_core::LAUNCHER_NAME)
        .inner_size(1180.0, 720.0)
        .min_inner_size(960.0, 600.0)
        .decorations(false)
        .shadow(true)
        .resizable(true)
        .center();
    let mut builder = builder.background_color(BACKGROUND);
    if let Some(dir) = data_dir {
        builder = builder.data_directory(dir);
    }
    builder.build()
}
