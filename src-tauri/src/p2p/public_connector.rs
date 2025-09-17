// 公网连接管理器 - 最佳实践组合方案
use std::net::{IpAddr, SocketAddr, TcpStream, UdpSocket};
use std::time::Duration;
use std::sync::Arc;
use tokio::sync::RwLock;
use serde::{Serialize, Deserialize};
use anyhow::{Result, anyhow};
use log::{info, warn, debug};

// 导入其他模块
use super::nat_traversal::{NatTraversal, PeerInfo, NatType};
use super::ipv6_direct::IPv6Direct;
use super::port_forward::{UPnPManager, DDNSClient, DDNSProvider, DDNSCredentials};

/// 连接方法优先级
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ConnectionMethod {
    IPv6Direct = 1,      // 最优先：IPv6 直连
    NatTraversal = 2,    // 次优先：NAT 穿透
    UPnPForward = 3,     // 第三：自动端口转发
    ManualForward = 4,   // 最后：手动配置
}

/// 连接信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicConnectionInfo {
    pub device_id: String,
    pub device_name: String,
    pub connection_methods: Vec<ConnectionEndpoint>,
    pub preferred_method: ConnectionMethod,
    pub timestamp: u64,
}

/// 连接端点信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectionEndpoint {
    pub method: ConnectionMethod,
    pub addresses: Vec<SocketAddr>,
    pub nat_type: Option<NatType>,
    pub ipv6_support: bool,
    pub metadata: serde_json::Value,
}

/// 连接状态
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ConnectionState {
    Discovering,
    Ready,
    Connecting,
    Connected,
    Failed(String),
}

/// 公网连接管理器
pub struct PublicConnector {
    device_id: String,
    device_name: String,
    state: Arc<RwLock<ConnectionState>>,
    local_info: Arc<RwLock<Option<PublicConnectionInfo>>>,
    nat_traversal: Option<NatTraversal>,
    ipv6_direct: Option<IPv6Direct>,
    config: ConnectorConfig,
}

/// 连接器配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectorConfig {
    pub enable_ipv6: bool,
    pub enable_nat_traversal: bool,
    pub enable_upnp: bool,
    pub enable_ddns: bool,
    pub stun_servers: Vec<String>,
    pub preferred_port: u16,
    pub connection_timeout: Duration,
    pub ddns_config: Option<DDNSConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DDNSConfig {
    pub provider: String,
    pub hostname: String,
    pub token: Option<String>,
}

impl Default for ConnectorConfig {
    fn default() -> Self {
        Self {
            enable_ipv6: true,
            enable_nat_traversal: true,
            enable_upnp: true,
            enable_ddns: false,
            stun_servers: vec![
                "stun.l.google.com:19302".to_string(),
                "stun1.l.google.com:19302".to_string(),
                "stun.stunprotocol.org:3478".to_string(),
            ],
            preferred_port: 8888,
            connection_timeout: Duration::from_secs(30),
            ddns_config: None,
        }
    }
}

impl PublicConnector {
    /// 创建新的公网连接管理器
    pub async fn new(device_name: String, config: ConnectorConfig) -> Result<Self> {
        let device_id = uuid::Uuid::new_v4().to_string();
        
        // 初始化 IPv6
        let ipv6_direct = if config.enable_ipv6 {
            match IPv6Direct::new() {
                Ok(ipv6) => {
                    info!("✅ IPv6 支持已启用");
                    Some(ipv6)
                }
                Err(e) => {
                    warn!("⚠️ IPv6 不可用: {}", e);
                    None
                }
            }
        } else {
            None
        };

        // 初始化 NAT 穿透
        let nat_traversal = if config.enable_nat_traversal {
            match NatTraversal::new().await {
                Ok(nat) => {
                    info!("✅ NAT 穿透已启用");
                    Some(nat)
                }
                Err(e) => {
                    warn!("⚠️ NAT 穿透初始化失败: {}", e);
                    None
                }
            }
        } else {
            None
        };

        Ok(Self {
            device_id,
            device_name,
            state: Arc::new(RwLock::new(ConnectionState::Discovering)),
            local_info: Arc::new(RwLock::new(None)),
            nat_traversal,
            ipv6_direct,
            config,
        })
    }

    /// 发现并准备所有可用的连接方法
    pub async fn discover_endpoints(&mut self) -> Result<PublicConnectionInfo> {
        info!("🔍 开始发现公网连接端点...");
        *self.state.write().await = ConnectionState::Discovering;

        let mut connection_methods = Vec::new();
        let mut preferred_method = ConnectionMethod::ManualForward;

        // 1. 尝试 IPv6
        if let Some(ipv6) = &self.ipv6_direct {
            if let Ok(global_addrs) = self.discover_ipv6_endpoints(ipv6).await {
                if !global_addrs.is_empty() {
                    info!("✅ 发现 {} 个 IPv6 地址", global_addrs.len());
                    connection_methods.push(ConnectionEndpoint {
                        method: ConnectionMethod::IPv6Direct,
                        addresses: global_addrs,
                        nat_type: None,
                        ipv6_support: true,
                        metadata: serde_json::json!({
                            "type": "ipv6",
                            "direct": true
                        }),
                    });
                    preferred_method = ConnectionMethod::IPv6Direct;
                }
            }
        }

        // 2. 尝试 NAT 穿透
        if let Some(nat) = &self.nat_traversal {
            match nat.discover_public_address().await {
                Ok(peer_info) => {
                    info!("✅ NAT 类型: {:?}, 公网地址: {}", peer_info.nat_type, peer_info.public_addr);
                    
                    // 根据 NAT 类型判断穿透可能性
                    let can_traverse = match &peer_info.nat_type {
                        NatType::OpenInternet | NatType::FullCone | NatType::RestrictedCone => true,
                        NatType::PortRestricted => true, // 可能成功
                        NatType::Symmetric => false, // 很难成功
                    };

                    if can_traverse {
                        connection_methods.push(ConnectionEndpoint {
                            method: ConnectionMethod::NatTraversal,
                            addresses: vec![peer_info.public_addr, peer_info.private_addr],
                            nat_type: Some(peer_info.nat_type.clone()),
                            ipv6_support: false,
                            metadata: serde_json::json!({
                                "type": "nat_traversal",
                                "nat_type": format!("{:?}", peer_info.nat_type),
                                "peer_id": peer_info.id
                            }),
                        });
                        
                        if preferred_method == ConnectionMethod::ManualForward {
                            preferred_method = ConnectionMethod::NatTraversal;
                        }
                    }
                }
                Err(e) => {
                    warn!("NAT 发现失败: {}", e);
                }
            }
        }

        // 3. 尝试 UPnP 自动端口转发
        if self.config.enable_upnp {
            match self.setup_upnp_forward().await {
                Ok(addr) => {
                    info!("✅ UPnP 端口转发成功: {}", addr);
                    connection_methods.push(ConnectionEndpoint {
                        method: ConnectionMethod::UPnPForward,
                        addresses: vec![addr],
                        nat_type: None,
                        ipv6_support: false,
                        metadata: serde_json::json!({
                            "type": "upnp",
                            "auto_forward": true
                        }),
                    });
                    
                    if preferred_method == ConnectionMethod::ManualForward {
                        preferred_method = ConnectionMethod::UPnPForward;
                    }
                }
                Err(e) => {
                    warn!("UPnP 配置失败: {}", e);
                }
            }
        }

        // 4. DDNS 配置（如果启用）
        if self.config.enable_ddns {
            if let Some(ddns_config) = &self.config.ddns_config {
                match self.setup_ddns(ddns_config).await {
                    Ok(endpoint) => {
                        info!("✅ DDNS 配置成功: {}", ddns_config.hostname);
                        connection_methods.push(endpoint);
                    }
                    Err(e) => {
                        warn!("DDNS 配置失败: {}", e);
                    }
                }
            }
        }

        // 5. 本地地址作为备选
        self.add_local_endpoints(&mut connection_methods).await;

        let connection_info = PublicConnectionInfo {
            device_id: self.device_id.clone(),
            device_name: self.device_name.clone(),
            connection_methods,
            preferred_method,
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        };

        *self.local_info.write().await = Some(connection_info.clone());
        *self.state.write().await = ConnectionState::Ready;
        
        info!("📊 发现完成: {} 种连接方法可用", connection_info.connection_methods.len());
        Ok(connection_info)
    }

    /// 连接到远程对等端
    pub async fn connect_to_peer(&self, peer_info: PublicConnectionInfo) -> Result<TcpStream> {
        info!("🔌 尝试连接到: {}", peer_info.device_name);
        *self.state.write().await = ConnectionState::Connecting;

        // 按优先级排序连接方法
        let mut methods = peer_info.connection_methods.clone();
        methods.sort_by_key(|m| m.method);

        // 依次尝试每种连接方法
        for endpoint in methods {
            info!("尝试方法: {:?}", endpoint.method);
            
            match endpoint.method {
                ConnectionMethod::IPv6Direct => {
                    if let Ok(stream) = self.try_ipv6_connect(&endpoint.addresses).await {
                        *self.state.write().await = ConnectionState::Connected;
                        info!("✅ IPv6 直连成功！");
                        return Ok(stream);
                    }
                }
                ConnectionMethod::NatTraversal => {
                    if let Some(nat) = &self.nat_traversal {
                        // 从 metadata 中提取 peer 信息
                        if let Ok(stream) = self.try_nat_traversal(nat, &peer_info).await {
                            *self.state.write().await = ConnectionState::Connected;
                            info!("✅ NAT 穿透成功！");
                            return Ok(stream);
                        }
                    }
                }
                ConnectionMethod::UPnPForward | ConnectionMethod::ManualForward => {
                    if let Ok(stream) = self.try_direct_connect(&endpoint.addresses).await {
                        *self.state.write().await = ConnectionState::Connected;
                        info!("✅ 直接连接成功！");
                        return Ok(stream);
                    }
                }
            }
        }

        let error = "所有连接方法均失败".to_string();
        *self.state.write().await = ConnectionState::Failed(error.clone());
        Err(anyhow!(error))
    }

    /// 尝试 IPv6 连接
    async fn try_ipv6_connect(&self, addresses: &[SocketAddr]) -> Result<TcpStream> {
        for addr in addresses {
            debug!("尝试 IPv6 连接: {}", addr);
            match tokio::time::timeout(
                self.config.connection_timeout,
                tokio::net::TcpStream::connect(addr)
            ).await {
                Ok(Ok(stream)) => {
                    return Ok(stream.into_std()?);
                }
                Ok(Err(e)) => {
                    debug!("IPv6 连接失败: {}", e);
                }
                Err(_) => {
                    debug!("IPv6 连接超时");
                }
            }
        }
        Err(anyhow!("IPv6 连接失败"))
    }

    /// 尝试 NAT 穿透
    async fn try_nat_traversal(&self, nat: &NatTraversal, peer_info: &PublicConnectionInfo) -> Result<TcpStream> {
        // 找到 NAT 穿透端点
        let nat_endpoint = peer_info.connection_methods.iter()
            .find(|e| e.method == ConnectionMethod::NatTraversal)
            .ok_or(anyhow!("未找到 NAT 穿透端点"))?;

        // 构造 PeerInfo
        let remote_peer = PeerInfo {
            id: peer_info.device_id.clone(),
            public_addr: nat_endpoint.addresses[0],
            private_addr: nat_endpoint.addresses.get(1).copied()
                .unwrap_or(nat_endpoint.addresses[0]),
            nat_type: nat_endpoint.nat_type.clone().unwrap_or(NatType::FullCone),
        };

        // 先尝试 UDP 打洞
        match nat.establish_udp_connection(remote_peer.clone()).await {
            Ok(_) => {
                info!("UDP 打洞成功，尝试建立 TCP 连接");
                // UDP 成功后尝试 TCP
                nat.establish_tcp_connection(remote_peer).await
            }
            Err(e) => {
                warn!("UDP 打洞失败: {}, 直接尝试 TCP", e);
                nat.establish_tcp_connection(remote_peer).await
            }
        }
    }

    /// 尝试直接连接
    async fn try_direct_connect(&self, addresses: &[SocketAddr]) -> Result<TcpStream> {
        for addr in addresses {
            debug!("尝试直接连接: {}", addr);
            match TcpStream::connect_timeout(addr, self.config.connection_timeout) {
                Ok(stream) => {
                    return Ok(stream);
                }
                Err(e) => {
                    debug!("直接连接失败: {}", e);
                }
            }
        }
        Err(anyhow!("直接连接失败"))
    }

    /// 发现 IPv6 端点
    async fn discover_ipv6_endpoints(&self, ipv6: &IPv6Direct) -> Result<Vec<SocketAddr>> {
        let mut endpoints = Vec::new();
        
        // 获取全球单播地址
        for addr in ipv6.get_global_unicast_addresses() {
            endpoints.push(SocketAddr::new(
                IpAddr::V6(addr),
                self.config.preferred_port
            ));
        }
        
        // 获取唯一本地地址
        for addr in ipv6.get_unique_local_addresses() {
            endpoints.push(SocketAddr::new(
                IpAddr::V6(addr),
                self.config.preferred_port
            ));
        }
        
        Ok(endpoints)
    }

    /// 设置 UPnP 端口转发
    async fn setup_upnp_forward(&self) -> Result<SocketAddr> {
        UPnPManager::auto_forward_port(
            self.config.preferred_port,
            self.config.preferred_port
        ).await?;
        
        // 获取公网 IP
        let public_ip = self.get_public_ip().await?;
        Ok(SocketAddr::new(public_ip, self.config.preferred_port))
    }

    /// 设置 DDNS
    async fn setup_ddns(&self, config: &DDNSConfig) -> Result<ConnectionEndpoint> {
        let provider = match config.provider.as_str() {
            "duckdns" => DDNSProvider::DuckDNS,
            "noip" => DDNSProvider::NoIP,
            _ => return Err(anyhow!("不支持的 DDNS 提供商")),
        };
        
        let ddns_client = DDNSClient::new(
            provider,
            config.hostname.clone(),
            DDNSCredentials {
                token: config.token.clone(),
                username: None,
                password: None,
            }
        );
        
        ddns_client.update().await?;
        
        // 解析域名获取 IP
        let public_ip = self.get_public_ip().await?;
        
        Ok(ConnectionEndpoint {
            method: ConnectionMethod::ManualForward,
            addresses: vec![SocketAddr::new(public_ip, self.config.preferred_port)],
            nat_type: None,
            ipv6_support: false,
            metadata: serde_json::json!({
                "type": "ddns",
                "hostname": config.hostname
            }),
        })
    }

    /// 添加本地端点
    async fn add_local_endpoints(&self, methods: &mut Vec<ConnectionEndpoint>) {
        use std::net::UdpSocket;
        
        // 获取本地 IP
        if let Ok(socket) = UdpSocket::bind("0.0.0.0:0") {
            if socket.connect("8.8.8.8:80").is_ok() {
                if let Ok(addr) = socket.local_addr() {
                    methods.push(ConnectionEndpoint {
                        method: ConnectionMethod::ManualForward,
                        addresses: vec![SocketAddr::new(addr.ip(), self.config.preferred_port)],
                        nat_type: None,
                        ipv6_support: false,
                        metadata: serde_json::json!({
                            "type": "local",
                            "interface": "primary"
                        }),
                    });
                }
            }
        }
    }

    /// 获取公网 IP
    async fn get_public_ip(&self) -> Result<IpAddr> {
        // 简单实现，实际应该使用多个服务
        let socket = UdpSocket::bind("0.0.0.0:0")?;
        socket.connect("8.8.8.8:80")?;
        let addr = socket.local_addr()?;
        Ok(addr.ip())
    }

    /// 获取连接信息（用于分享）
    pub async fn get_connection_info(&self) -> Result<PublicConnectionInfo> {
        self.local_info.read().await
            .clone()
            .ok_or(anyhow!("连接信息未初始化"))
    }

    /// 导出连接信息为 JSON
    pub async fn export_connection_string(&self) -> Result<String> {
        let info = self.get_connection_info().await?;
        let json = serde_json::to_string(&info)?;
        // 可以进行 base64 编码使其更紧凑
        use base64::{engine::general_purpose::STANDARD, Engine as _};
        Ok(STANDARD.encode(json))
    }

    /// 从 JSON 导入连接信息
    pub fn import_connection_string(connection_str: &str) -> Result<PublicConnectionInfo> {
        // 尝试 base64 解码
        use base64::{engine::general_purpose::STANDARD, Engine as _};
        let json = if let Ok(decoded) = STANDARD.decode(connection_str) {
            String::from_utf8(decoded)?
        } else {
            connection_str.to_string()
        };
        
        Ok(serde_json::from_str(&json)?)
    }
}

/// 连接建立助手函数
pub async fn establish_best_connection(
    local_name: String,
    remote_info: PublicConnectionInfo,
    config: Option<ConnectorConfig>
) -> Result<TcpStream> {
    let config = config.unwrap_or_default();
    let mut connector = PublicConnector::new(local_name, config).await?;
    
    // 发现本地端点
    connector.discover_endpoints().await?;
    
    // 连接到远程
    connector.connect_to_peer(remote_info).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_endpoint_discovery() {
        let config = ConnectorConfig::default();
        let mut connector = PublicConnector::new("测试设备".to_string(), config).await.unwrap();
        
        let info = connector.discover_endpoints().await.unwrap();
        assert!(!info.connection_methods.is_empty());
        println!("发现的连接方法: {:?}", info);
    }

    #[tokio::test]
    async fn test_connection_string() {
        let config = ConnectorConfig::default();
        let mut connector = PublicConnector::new("测试设备".to_string(), config).await.unwrap();
        
        connector.discover_endpoints().await.unwrap();
        let connection_str = connector.export_connection_string().await.unwrap();
        
        let imported = PublicConnector::import_connection_string(&connection_str).unwrap();
        assert_eq!(imported.device_name, "测试设备");
    }
}