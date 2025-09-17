pub mod public_commands;

use crate::p2p::{Device, TransferProgress, FileInfo, P2PNetworkManager};
use crate::p2p::performance::{NetworkStats, TransferOptimization};
use crate::p2p::error_handling::{ErrorStats, ErrorRecord};
use crate::p2p::transfer::FileTransferEngine;
use std::sync::Arc;
use tauri::{command, State, WebviewWindow as Window, Emitter};
use tokio::sync::RwLock;
use log::{info, error, warn, debug};
use serde::{Serialize, Deserialize};
use tokio::net::TcpListener;

pub use public_commands::*;

// 应用状态
pub struct AppState {
    pub network_manager: Arc<RwLock<Option<P2PNetworkManager>>>,
    pub transfer_engine: Arc<RwLock<Option<FileTransferEngine>>>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            network_manager: Arc::new(RwLock::new(None)),
            transfer_engine: Arc::new(RwLock::new(None)),
        }
    }
}

// 查找可用端口的辅助函数
async fn find_available_port(start_port: u16) -> Option<u16> {
    for port in start_port..(start_port + 100) {
        if is_port_available(port).await {
            return Some(port);
        }
    }
    None
}

// 检查端口是否可用
async fn is_port_available(port: u16) -> bool {
    let addr = format!("0.0.0.0:{}", port);
    match TcpListener::bind(&addr).await {
        Ok(_) => {
            info!("端口 {} 可用", port);
            true
        }
        Err(_) => {
            debug!("端口 {} 被占用", port);
            false
        }
    }
}

#[command]
pub async fn init_p2p_network(
    device_name: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    info!("初始化P2P网络 - 设备名称: {}", device_name);
    
    // 尝试使用动态端口分配，从8080开始尝试
    let mut network_manager = match find_available_port(8080).await {
        Some(port) => {
            info!("使用端口: {}", port);
            P2PNetworkManager::new(device_name, port)
        }
        None => {
            error!("无法找到可用端口");
            return Err("无法找到可用端口".to_string());
        }
    };
    
    match network_manager.start().await {
        Ok(_) => {
            let local_device_id = network_manager.get_local_device().id.clone();
            
            // 保存网络管理器到状态
            let mut manager_guard = state.network_manager.write().await;
            *manager_guard = Some(network_manager);
            drop(manager_guard);
            
            info!("P2P网络初始化成功");
            Ok(local_device_id)
        }
        Err(e) => {
            error!("P2P网络初始化失败: {}", e);
            Err(e.to_string())
        }
    }
}

#[command]
pub async fn get_discovered_devices(
    state: State<'_, AppState>,
) -> Result<Vec<Device>, String> {
    let manager_guard = state.network_manager.read().await;
    
    if let Some(ref manager) = *manager_guard {
        let devices = manager.get_discovered_devices().await;
        info!("获取发现的设备数量: {}", devices.len());
        Ok(devices)
    } else {
        warn!("P2P网络未初始化");
        Err("P2P network not initialized".to_string())
    }
}

#[command]
pub async fn connect_to_device(
    device_id: String,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    info!("前端请求连接设备: {}", device_id);
    
    let manager_guard = state.network_manager.read().await;
    
    if let Some(ref manager) = *manager_guard {
        match manager.connect_to_device(&device_id).await {
            Ok(success) => {
                info!("设备连接结果: {}", success);
                Ok(success)
            }
            Err(e) => {
                error!("设备连接失败: {}", e);
                Err(e)
            }
        }
    } else {
        warn!("P2P网络未初始化");
        Err("P2P network not initialized".to_string())
    }
}

#[command]
pub async fn get_connected_devices(
    state: State<'_, AppState>,
) -> Result<Vec<Device>, String> {
    let manager_guard = state.network_manager.read().await;
    
    if let Some(ref manager) = *manager_guard {
        let devices = manager.get_connected_devices().await;
        info!("获取已连接设备数量: {}", devices.len());
        Ok(devices)
    } else {
        Err("P2P network not initialized".to_string())
    }
}

#[command]
pub async fn send_files_to_device(
    device_id: String,
    files: Vec<FileInfo>,
    state: State<'_, AppState>,
) -> Result<String, String> {
    info!("发送文件到设备: {}, 文件数量: {}", device_id, files.len());
    
    let manager_guard = state.network_manager.read().await;
    
    if let Some(ref manager) = *manager_guard {
        match manager.start_file_transfer(&device_id, files).await {
            Ok(session_id) => {
                info!("文件传输启动成功，会话ID: {}", session_id);
                Ok(session_id)
            }
            Err(e) => {
                error!("文件传输启动失败: {}", e);
                Err(e)
            }
        }
    } else {
        Err("P2P network not initialized".to_string())
    }
}

#[command]
pub async fn get_transfer_progress(
    session_id: String,
    state: State<'_, AppState>,
) -> Result<Option<TransferProgress>, String> {
    let manager_guard = state.network_manager.read().await;
    
    if let Some(ref manager) = *manager_guard {
        let progress = manager.get_transfer_progress(&session_id).await;
        Ok(progress)
    } else {
        Err("P2P network not initialized".to_string())
    }
}

#[command]
pub async fn get_local_device_info(
    state: State<'_, AppState>,
) -> Result<Option<Device>, String> {
    let manager_guard = state.network_manager.read().await;
    
    if let Some(ref manager) = *manager_guard {
        let device = manager.get_local_device().clone();
        Ok(Some(device))
    } else {
        Ok(None)
    }
}

#[command]
pub async fn select_files_for_transfer(app: tauri::AppHandle) -> Result<Vec<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    
    info!("打开文件选择对话框");
    
    // 使用 Tauri dialog 插件选择文件
    let file_paths = app
        .dialog()
        .file()
        .add_filter("所有文件", &["*"])
        .add_filter("图片文件", &["jpg", "jpeg", "png", "gif", "bmp", "webp"])
        .add_filter("文档文件", &["pdf", "doc", "docx", "txt", "rtf", "md"])
        .add_filter("视频文件", &["mp4", "avi", "mkv", "mov", "wmv", "flv"])
        .add_filter("音频文件", &["mp3", "wav", "flac", "aac", "ogg", "m4a"])
        .add_filter("压缩文件", &["zip", "rar", "7z", "tar", "gz", "bz2"])
        .set_title("选择要传输的文件")
        .blocking_pick_files();
    
    match file_paths {
        Some(paths) => {
            let path_strings: Vec<String> = paths
                .iter()
                .map(|path| path.to_string())
                .collect();
            
            info!("用户选择了 {} 个文件", path_strings.len());
            for path in &path_strings {
                info!("选择的文件: {}", path);
            }
            
            Ok(path_strings)
        },
        None => {
            info!("用户取消了文件选择");
            Ok(vec![])
        }
    }
}

#[command]
pub async fn get_file_info(file_paths: Vec<String>) -> Result<Vec<FileInfo>, String> {
    use std::path::Path;
    
    use sha2::Digest;
    
    
    info!("开始读取 {} 个文件的信息", file_paths.len());
    
    let mut file_infos = Vec::new();
    
    for path_str in file_paths {
        let path = Path::new(&path_str);
        
        // 检查文件是否存在
        if !path.exists() {
            warn!("文件不存在: {}", path_str);
            continue;
        }
        
        // 检查是否是文件（不是目录）
        if !path.is_file() {
            warn!("路径不是文件: {}", path_str);
            continue;
        }
        
        match get_single_file_info(path).await {
            Ok(file_info) => {
                info!("成功读取文件信息: {} ({} 字节)", file_info.name, file_info.size);
                file_infos.push(file_info);
            }
            Err(e) => {
                error!("读取文件信息失败: {}: {}", path_str, e);
                // 继续处理其他文件，不返回错误
            }
        }
    }
    
    info!("成功读取 {} 个文件信息", file_infos.len());
    Ok(file_infos)
}

// 读取单个文件信息的辅助函数
async fn get_single_file_info(path: &std::path::Path) -> Result<FileInfo, Box<dyn std::error::Error + Send + Sync>> {
    
    use tokio::fs;
    
    
    
    // 获取文件元数据
    let metadata = fs::metadata(path).await?;
    let file_size = metadata.len();
    
    // 获取文件名
    let file_name = path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("unknown")
        .to_string();
    
    // 获取文件类型
    let file_type = get_mime_type(&file_name);
    
    // 计算文件校验和（对于大文件，只计算前 1MB）
    let checksum = calculate_file_checksum(path, file_size).await?;
    
    Ok(FileInfo {
        path: path.to_string_lossy().to_string(),
        name: file_name,
        size: file_size,
        checksum,
        file_type,
    })
}

// 计算文件校验和
async fn calculate_file_checksum(path: &std::path::Path, file_size: u64) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
    use tokio::fs::File;
    use tokio::io::AsyncReadExt;
    use sha2::{Sha256, Digest};
    
    let mut file = File::open(path).await?;
    let mut hasher = Sha256::new();
    
    // 对于大文件，只计算前 1MB 的校验和（提高性能）
    let read_size = std::cmp::min(file_size, 1024 * 1024); // 1MB
    let mut buffer = vec![0u8; read_size as usize];
    
    let bytes_read = file.read_exact(&mut buffer).await.unwrap_or({
        // 如果文件小于 1MB，只读取实际大小
        file_size as usize
    });
    
    if bytes_read > 0 {
        hasher.update(&buffer[..bytes_read]);
    }
    
    let result = hasher.finalize();
    Ok(format!("{:x}", result))
}

// 获取 MIME 类型的辅助函数
fn get_mime_type(filename: &str) -> String {
    let extension = std::path::Path::new(filename)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_lowercase();
    
    match extension.as_str() {
        // 图片文件
        "jpg" | "jpeg" => "image/jpeg".to_string(),
        "png" => "image/png".to_string(),
        "gif" => "image/gif".to_string(),
        "bmp" => "image/bmp".to_string(),
        "svg" => "image/svg+xml".to_string(),
        
        // 文档文件
        "pdf" => "application/pdf".to_string(),
        "doc" => "application/msword".to_string(),
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document".to_string(),
        "txt" => "text/plain".to_string(),
        "rtf" => "application/rtf".to_string(),
        
        // 视频文件
        "mp4" => "video/mp4".to_string(),
        "avi" => "video/x-msvideo".to_string(),
        "mkv" => "video/x-matroska".to_string(),
        "mov" => "video/quicktime".to_string(),
        
        // 音频文件
        "mp3" => "audio/mpeg".to_string(),
        "wav" => "audio/wav".to_string(),
        "flac" => "audio/flac".to_string(),
        "aac" => "audio/aac".to_string(),
        
        // 其他
        _ => "application/octet-stream".to_string(),
    }
}

// ==================== 性能监控相关命令 ====================

#[command]
pub async fn get_network_stats(
    state: State<'_, AppState>,
) -> Result<Option<NetworkStats>, String> {
    let engine_guard = state.transfer_engine.read().await;
    
    if let Some(ref engine) = *engine_guard {
        let stats = engine.get_network_stats().await;
        Ok(Some(stats))
    } else {
        Ok(None)
    }
}

#[command]
pub async fn get_transfer_optimization(
    state: State<'_, AppState>,
) -> Result<Option<TransferOptimization>, String> {
    let engine_guard = state.transfer_engine.read().await;
    
    if let Some(ref engine) = *engine_guard {
        let optimization = engine.get_transfer_optimization().await;
        Ok(Some(optimization))
    } else {
        Ok(None)
    }
}

#[command]
pub async fn perform_maintenance(
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let engine_guard = state.transfer_engine.read().await;
    
    if let Some(ref engine) = *engine_guard {
        engine.perform_maintenance().await;
        info!("执行系统维护成功");
        Ok(true)
    } else {
        warn!("传输引擎未初始化");
        Ok(false)
    }
}

#[command]
pub async fn detect_network_anomaly(
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    let engine_guard = state.transfer_engine.read().await;
    
    if let Some(ref engine) = *engine_guard {
        let anomaly = engine.detect_network_anomaly().await;
        if let Some(ref msg) = anomaly {
            warn!("检测到网络异常: {}", msg);
        }
        Ok(anomaly)
    } else {
        Ok(None)
    }
}

// ==================== 错误处理相关命令 ====================

#[command]
pub async fn get_error_stats(
    state: State<'_, AppState>,
) -> Result<Option<ErrorStats>, String> {
    let engine_guard = state.transfer_engine.read().await;
    
    if let Some(ref engine) = *engine_guard {
        let stats = engine.get_error_stats().await;
        Ok(Some(stats))
    } else {
        Ok(None)
    }
}

#[command]
pub async fn get_error_history(
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Vec<ErrorRecord>, String> {
    let engine_guard = state.transfer_engine.read().await;
    
    if let Some(ref engine) = *engine_guard {
        let history = engine.get_error_history(limit).await;
        Ok(history)
    } else {
        Ok(Vec::new())
    }
}

#[command]
pub async fn set_auto_recovery(
    enabled: bool,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let engine_guard = state.transfer_engine.read().await;
    
    if let Some(ref engine) = *engine_guard {
        engine.set_auto_recovery(enabled).await;
        info!("设置自动恢复: {}", if enabled { "启用" } else { "禁用" });
        Ok(true)
    } else {
        warn!("传输引擎未初始化");
        Ok(false)
    }
}

#[command]
pub async fn resume_transfer(
    state_file_path: String,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    let engine_guard = state.transfer_engine.read().await;
    
    if let Some(ref engine) = *engine_guard {
        match engine.resume_transfer(&state_file_path).await {
            Ok(session_id) => {
                info!("断点续传成功: {}", session_id);
                Ok(Some(session_id))
            }
            Err(e) => {
                error!("断点续传失败: {}", e);
                Err(e.to_string())
            }
        }
    } else {
        Err("传输引擎未初始化".to_string())
    }
}

// ==================== 系统状态命令 ====================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemStatus {
    pub network_initialized: bool,
    pub transfer_engine_initialized: bool,
    pub active_connections: usize,
    pub active_transfers: usize,
    pub total_errors: u64,
    pub current_bandwidth: f64,
}

#[command]
pub async fn get_system_status(
    state: State<'_, AppState>,
) -> Result<SystemStatus, String> {
    let network_guard = state.network_manager.read().await;
    let engine_guard = state.transfer_engine.read().await;
    
    let network_initialized = network_guard.is_some();
    let transfer_engine_initialized = engine_guard.is_some();
    
    let mut status = SystemStatus {
        network_initialized,
        transfer_engine_initialized,
        active_connections: 0,
        active_transfers: 0,
        total_errors: 0,
        current_bandwidth: 0.0,
    };
    
    // 获取网络状态
    if let Some(ref manager) = *network_guard {
        let connected_devices = manager.get_connected_devices().await;
        status.active_connections = connected_devices.len();
    }
    
    // 获取传输引擎状态
    if let Some(ref engine) = *engine_guard {
        let active_transfers = engine.get_active_transfers().await;
        status.active_transfers = active_transfers.len();
        
        let error_stats = engine.get_error_stats().await;
        status.total_errors = error_stats.total_errors;
        
        let network_stats = engine.get_network_stats().await;
        status.current_bandwidth = network_stats.current_bandwidth;
    }
    
    Ok(status)
}

// ==================== 事件通知命令 ====================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationEvent {
    pub event_type: String,
    pub title: String,
    pub message: String,
    pub level: String, // "info", "warning", "error"
    pub timestamp: u64,
}

#[command]
pub async fn send_notification(
    window: Window,
    event: NotificationEvent,
) -> Result<(), String> {
    match window.emit("notification", &event) {
        Ok(_) => {
            info!("发送通知: {} - {}", event.title, event.message);
            Ok(())
        }
        Err(e) => {
            error!("发送通知失败: {}", e);
            Err(e.to_string())
        }
    }
}

// ==================== 数据导出命令 ====================

#[command]
pub async fn export_performance_report(
    state: State<'_, AppState>,
) -> Result<String, String> {
    let engine_guard = state.transfer_engine.read().await;
    
    if let Some(ref engine) = *engine_guard {
        let network_stats = engine.get_network_stats().await;
        let error_stats = engine.get_error_stats().await;
        let optimization = engine.get_transfer_optimization().await;
        
        let report = serde_json::json!({
            "timestamp": std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
            "network_stats": network_stats,
            "error_stats": error_stats,
            "optimization": optimization,
        });
        
        match serde_json::to_string_pretty(&report) {
            Ok(json_string) => {
                info!("性能报告生成成功");
                Ok(json_string)
            }
            Err(e) => {
                error!("性能报告生成失败: {}", e);
                Err(e.to_string())
            }
        }
    } else {
        Err("传输引擎未初始化".to_string())
    }
}
