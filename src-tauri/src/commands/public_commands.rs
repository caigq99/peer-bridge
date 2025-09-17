// 公网连接相关的 Tauri 命令
use crate::p2p::public_connector::{
    PublicConnector, PublicConnectionInfo, ConnectorConfig, DDNSConfig
};
use std::sync::Arc;
use tauri::{command, State};
use tokio::sync::RwLock;
use serde::{Serialize, Deserialize};
use log::{info, warn, error};

/// 公网连接管理状态
pub struct PublicConnectorState {
    pub connector: Arc<RwLock<Option<PublicConnector>>>,
    pub connection_info: Arc<RwLock<Option<PublicConnectionInfo>>>,
}

impl PublicConnectorState {
    pub fn new() -> Self {
        Self {
            connector: Arc::new(RwLock::new(None)),
            connection_info: Arc::new(RwLock::new(None)),
        }
    }
}

/// 配置请求结构
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicConnectorConfigRequest {
    pub device_name: String,
    pub enable_ipv6: bool,
    pub enable_nat_traversal: bool,
    pub enable_upnp: bool,
    pub enable_ddns: bool,
    pub preferred_port: u16,
    pub ddns_provider: Option<String>,
    pub ddns_hostname: Option<String>,
    pub ddns_token: Option<String>,
}

impl From<PublicConnectorConfigRequest> for ConnectorConfig {
    fn from(req: PublicConnectorConfigRequest) -> Self {
        let ddns_config = if req.enable_ddns {
            req.ddns_provider.and_then(|provider| {
                req.ddns_hostname.map(|hostname| {
                    DDNSConfig {
                        provider,
                        hostname,
                        token: req.ddns_token,
                    }
                })
            })
        } else {
            None
        };

        ConnectorConfig {
            enable_ipv6: req.enable_ipv6,
            enable_nat_traversal: req.enable_nat_traversal,
            enable_upnp: req.enable_upnp,
            enable_ddns: req.enable_ddns,
            stun_servers: vec![
                "stun.l.google.com:19302".to_string(),
                "stun1.l.google.com:19302".to_string(),
                "stun.stunprotocol.org:3478".to_string(),
            ],
            preferred_port: req.preferred_port,
            connection_timeout: std::time::Duration::from_secs(30),
            ddns_config,
        }
    }
}

/// 初始化公网连接
#[command]
pub async fn init_public_connector(
    config: PublicConnectorConfigRequest,
    state: State<'_, PublicConnectorState>,
) -> Result<String, String> {
    info!("初始化公网连接 - 设备名称: {}", config.device_name);
    
    let device_name = config.device_name.clone();
    let connector_config: ConnectorConfig = config.into();
    
    match PublicConnector::new(device_name, connector_config).await {
        Ok(mut connector) => {
            // 立即开始发现端点
            match connector.discover_endpoints().await {
                Ok(info) => {
                    let device_id = info.device_id.clone();
                    
                    // 保存连接信息
                    *state.connection_info.write().await = Some(info);
                    
                    // 保存连接器
                    *state.connector.write().await = Some(connector);
                    
                    info!("公网连接初始化成功");
                    Ok(device_id)
                }
                Err(e) => {
                    error!("端点发现失败: {}", e);
                    Err(format!("Failed to discover endpoints: {}", e))
                }
            }
        }
        Err(e) => {
            error!("公网连接初始化失败: {}", e);
            Err(format!("Failed to initialize public connector: {}", e))
        }
    }
}

/// 获取本地连接信息
#[command]
pub async fn get_public_connection_info(
    state: State<'_, PublicConnectorState>,
) -> Result<Option<PublicConnectionInfo>, String> {
    let info = state.connection_info.read().await;
    Ok(info.clone())
}

/// 导出连接字符串（用于分享）
#[command]
pub async fn export_connection_string(
    state: State<'_, PublicConnectorState>,
) -> Result<String, String> {
    let connector_guard = state.connector.read().await;
    
    if let Some(ref connector) = *connector_guard {
        match connector.export_connection_string().await {
            Ok(connection_str) => {
                info!("导出连接字符串成功");
                Ok(connection_str)
            }
            Err(e) => {
                error!("导出连接字符串失败: {}", e);
                Err(e.to_string())
            }
        }
    } else {
        Err("Public connector not initialized".to_string())
    }
}

/// 导入连接字符串（从对方获取）
#[command]
pub async fn import_connection_string(
    connection_str: String,
) -> Result<PublicConnectionInfo, String> {
    match PublicConnector::import_connection_string(&connection_str) {
        Ok(info) => {
            info!("导入连接信息成功: {}", info.device_name);
            Ok(info)
        }
        Err(e) => {
            error!("导入连接信息失败: {}", e);
            Err(e.to_string())
        }
    }
}

/// 连接到远程设备（使用公网）
#[command]
pub async fn connect_public_peer(
    remote_info: PublicConnectionInfo,
    state: State<'_, PublicConnectorState>,
) -> Result<bool, String> {
    info!("尝试公网连接到: {}", remote_info.device_name);
    
    let connector_guard = state.connector.read().await;
    
    if let Some(ref connector) = *connector_guard {
        match connector.connect_to_peer(remote_info).await {
            Ok(_stream) => {
                info!("公网连接成功!");
                // TODO: 将 stream 传递给传输管理器
                Ok(true)
            }
            Err(e) => {
                error!("公网连接失败: {}", e);
                Err(e.to_string())
            }
        }
    } else {
        Err("Public connector not initialized".to_string())
    }
}

/// 刷新端点发现
#[command]
pub async fn refresh_public_endpoints(
    state: State<'_, PublicConnectorState>,
) -> Result<PublicConnectionInfo, String> {
    let mut connector_guard = state.connector.write().await;
    
    if let Some(ref mut connector) = *connector_guard {
        match connector.discover_endpoints().await {
            Ok(info) => {
                // 更新连接信息
                *state.connection_info.write().await = Some(info.clone());
                info!("端点刷新成功");
                Ok(info)
            }
            Err(e) => {
                error!("端点刷新失败: {}", e);
                Err(e.to_string())
            }
        }
    } else {
        Err("Public connector not initialized".to_string())
    }
}

/// 检测 NAT 类型
#[command]
pub async fn detect_nat_type(
    state: State<'_, PublicConnectorState>,
) -> Result<String, String> {
    let info = state.connection_info.read().await;
    
    if let Some(ref conn_info) = *info {
        // 查找 NAT 穿透端点
        for endpoint in &conn_info.connection_methods {
            if let Some(nat_type) = &endpoint.nat_type {
                return Ok(format!("{:?}", nat_type));
            }
        }
        Ok("Unknown".to_string())
    } else {
        Err("Connection info not available".to_string())
    }
}

/// 测试公网连接可达性
#[command]
pub async fn test_public_reachability(
    port: u16,
) -> Result<bool, String> {
    use std::net::TcpListener;
    
    // 尝试在指定端口监听
    match TcpListener::bind(format!("0.0.0.0:{}", port)) {
        Ok(_listener) => {
            info!("端口 {} 可用", port);
            // TODO: 实际应该从外部测试连接
            Ok(true)
        }
        Err(e) => {
            warn!("端口 {} 不可用: {}", port, e);
            Ok(false)
        }
    }
}

/// 获取公网 IP 地址
#[command]
pub async fn get_public_ip() -> Result<String, String> {
    // 使用多个服务获取公网 IP
    let services = vec![
        "https://api.ipify.org",
        "https://icanhazip.com",
        "https://checkip.amazonaws.com",
    ];
    
    for service in services {
        if let Ok(resp) = reqwest::get(service).await {
            if let Ok(text) = resp.text().await {
                let ip = text.trim().to_string();
                if !ip.is_empty() {
                    info!("获取公网 IP: {}", ip);
                    return Ok(ip);
                }
            }
        }
    }
    
    Err("Failed to get public IP".to_string())
}

/// 简化的连接信息（用于前端显示）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimpleConnectionInfo {
    pub device_id: String,
    pub device_name: String,
    pub ipv6_available: bool,
    pub nat_type: String,
    pub upnp_available: bool,
    pub public_ip: Option<String>,
    pub connection_string: String,
    pub preferred_method: String,
}

/// 获取简化的连接信息
#[command]
pub async fn get_simple_connection_info(
    state: State<'_, PublicConnectorState>,
) -> Result<Option<SimpleConnectionInfo>, String> {
    let info_guard = state.connection_info.read().await;
    let connector_guard = state.connector.read().await;
    
    if let (Some(ref info), Some(ref connector)) = (&*info_guard, &*connector_guard) {
        let connection_string = connector.export_connection_string().await
            .unwrap_or_else(|_| "".to_string());
        
        // 检查各种连接方法的可用性
        let mut ipv6_available = false;
        let mut nat_type = "Unknown".to_string();
        let mut upnp_available = false;
        
        for endpoint in &info.connection_methods {
            if endpoint.ipv6_support {
                ipv6_available = true;
            }
            if let Some(nt) = &endpoint.nat_type {
                nat_type = format!("{:?}", nt);
            }
            if endpoint.metadata.get("type") == Some(&serde_json::json!("upnp")) {
                upnp_available = true;
            }
        }
        
        // 获取公网 IP
        let public_ip = (get_public_ip().await).ok();
        
        Ok(Some(SimpleConnectionInfo {
            device_id: info.device_id.clone(),
            device_name: info.device_name.clone(),
            ipv6_available,
            nat_type,
            upnp_available,
            public_ip,
            connection_string,
            preferred_method: format!("{:?}", info.preferred_method),
        }))
    } else {
        Ok(None)
    }
}