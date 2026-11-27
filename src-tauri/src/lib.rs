pub mod adblock;
pub mod audio;
pub mod bridge;
pub mod browser;
pub mod commands;
pub mod discord;
pub mod state;

use std::sync::Arc;

use uuid::Uuid;

use crate::audio::recorder::spawn_pacemaker;
use crate::bridge::start_bridge;
use crate::browser::setup_browser_window;
use crate::state::{AppState, BridgeInfo, PersistedConfig};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let config = PersistedConfig::load();
    let initial_bridge = BridgeInfo {
        port: 0,
        token: Uuid::new_v4().simple().to_string(),
    };
    let app_state = AppState::new(config, initial_bridge);

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(Arc::clone(&app_state))
        .setup(move |app| {
            let handle = app.handle().clone();
            let state_bridge = Arc::clone(&app_state);

            tauri::async_runtime::block_on(async {
                match start_bridge(Arc::clone(&state_bridge), handle.clone()).await {
                    Ok(info) => {
                        let start_url = info.start_url();
                        if let Some(tab) = state_bridge.tabs.write().await.first_mut() {
                            tab.url = start_url;
                        }
                    }
                    Err(err) => {
                        eprintln!("[dubcast] local bridge start error: {err}");
                    }
                }
            });

            spawn_pacemaker(handle.clone(), Arc::clone(&app_state.recorder));
            setup_browser_window(&handle, Arc::clone(&app_state))
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_bootstrap,
            commands::layout_set_mode,
            commands::browser_tab_new,
            commands::browser_tab_switch,
            commands::browser_tab_close,
            commands::browser_navigate,
            commands::browser_back,
            commands::browser_forward,
            commands::browser_reload,
            commands::browser_open_local_video,
            commands::browser_video_control,
            commands::bookmarks_save,
            commands::adblock_get_state,
            commands::adblock_update_config,
            commands::adblock_toggle_whitelist,
            commands::adblock_clear_log,
            commands::discord_connect,
            commands::discord_disconnect,
            commands::discord_list_guilds,
            commands::discord_join_voice,
            commands::discord_leave_voice,
            commands::discord_sync_roles,
            commands::discord_post_role_board,
            commands::demo_room_toggle,
            commands::roles_upsert,
            commands::roles_delete,
            commands::roles_assign,
            commands::project_update_settings,
            commands::tracks_list,
            commands::tracks_update_control,
            commands::local_mic_list_devices,
            commands::local_mic_toggle,
            commands::rec_start,
            commands::rec_pause,
            commands::rec_resume,
            commands::rec_stop,
            commands::rec_add_marker,
            commands::takes_list,
            commands::takes_delete,
            commands::takes_export_mixdown,
            commands::takes_export_reaper,
            commands::takes_export_audacity,
            commands::takes_open_folder,
        ])
        .run(tauri::generate_context!())
        .expect("error while running DubCast");
}
