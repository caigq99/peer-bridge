#![allow(dead_code)]

mod p2p;
mod commands;

use commands::{AppState, PublicConnectorState};
use tauri::Manager;

// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    env_logger::init();
    
    let app_state = AppState::new();
    let public_connector_state = PublicConnectorState::new();
    
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_shell::init())
        .manage(app_state)
        .manage(public_connector_state)
        .invoke_handler(tauri::generate_handler![
            greet,
            // 网络管理命令
            commands::init_p2p_network,
            commands::get_discovered_devices,
            commands::connect_to_device,
            commands::get_connected_devices,
            commands::send_files_to_device,
            commands::get_transfer_progress,
            commands::get_local_device_info,
            commands::select_files_for_transfer,
            commands::get_file_info,
            // 性能监控命令
            commands::get_network_stats,
            commands::get_transfer_optimization,
            commands::perform_maintenance,
            commands::detect_network_anomaly,
            // 错误处理命令
            commands::get_error_stats,
            commands::get_error_history,
            commands::set_auto_recovery,
            commands::resume_transfer,
            // 系统状态命令
            commands::get_system_status,
            commands::send_notification,
            commands::export_performance_report,
            // 公网连接命令
            commands::init_public_connector,
            commands::get_public_connection_info,
            commands::export_connection_string,
            commands::import_connection_string,
            commands::connect_public_peer,
            commands::refresh_public_endpoints,
            commands::detect_nat_type,
            commands::test_public_reachability,
            commands::get_public_ip,
            commands::get_simple_connection_info
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
