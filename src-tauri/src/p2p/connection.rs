use crate::p2p::types::Device;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::Mutex;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener as TokioTcpListener, TcpStream as TokioTcpStream};
use serde::{Serialize, Deserialize};
use log::{info, warn, error, debug};
use anyhow::{Result, anyhow};
use uuid::Uuid;

// P2P 连接消息类型
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum P2PMessage {
    // 握手阶段
    HandshakeRequest {
        device_name: String,
        device_id: String,
        protocol_version: String,
    },
    HandshakeResponse {
        device_name: String,
        device_id: String,
        protocol_version: String,
        accepted: bool,
    },
    
    // 安全密钥交换
    KeyExchange {
        session_id: String,
        exchange_data: String, // Base64 编码的密钥交换数据
    },
    
    // 文件传输协议
    FileTransferRequest {
        session_id: String,
        file_name: String,
        file_size: u64,
        file_hash: String,
        encrypted: bool, // 是否启用加密
    },
    FileTransferResponse {
        session_id: String,
        accepted: bool,
        reason: Option<String>,
        encryption_enabled: bool,
    },
    
    // 加密的文件块
    EncryptedFileChunk {
        session_id: String,
        chunk_id: u32,
        total_chunks: u32,
        encrypted_data: String, // Base64 编码的加密数据
        signature: String, // 数据签名
    },
    
    // 普通文件块（向后兼容）
    FileChunk {
        session_id: String,
        chunk_id: u32,
        total_chunks: u32,
        data: Vec<u8>,
        checksum: String,
    },
    
    ChunkAck {
        session_id: String,
        chunk_id: u32,
        success: bool,
        verification_hash: Option<String>, // 验证哈希
    },
    
    TransferComplete {
        session_id: String,
        success: bool,
        total_chunks: u32,
        final_hash: Option<String>, // 最终文件哈希
    },
    
    // 控制消息
    Ping,
    Pong,
    Disconnect { reason: String },
}

// P2P 连接状态
#[derive(Debug, Clone)]
pub enum ConnectionState {
    Connecting,
    Connected,
    Handshaking,
    Ready,
    Transferring,
    Disconnected,
    Error(String),
}

// P2P 连接实例
pub struct P2PConnection {
    pub device: Device,
    pub stream: Arc<Mutex<TokioTcpStream>>,
    pub state: Arc<Mutex<ConnectionState>>,
    pub session_id: String,
}

impl P2PConnection {
    pub fn new(device: Device, stream: TokioTcpStream) -> Self {
        Self {
            device,
            stream: Arc::new(Mutex::new(stream)),
            state: Arc::new(Mutex::new(ConnectionState::Connected)),
            session_id: Uuid::new_v4().to_string(),
        }
    }
    
    // 发送握手请求
    pub async fn perform_handshake(&self, local_device: &Device) -> Result<bool> {
        info!("开始与设备 {} 进行握手", self.device.name);
        
        // 更新状态为握手中
        {
            let mut state = self.state.lock().await;
            *state = ConnectionState::Handshaking;
        }
        
        let handshake_request = P2PMessage::HandshakeRequest {
            device_name: local_device.name.clone(),
            device_id: local_device.id.clone(),
            protocol_version: "1.0.0".to_string(),
        };
        
        // 发送握手请求
        self.send_message(&handshake_request).await?;
        
        // 等待握手响应
        if let Some(response) = self.receive_message().await? {
            match response {
                P2PMessage::HandshakeResponse { accepted, device_name, .. } => {
                    if accepted {
                        info!("与设备 {} 握手成功", device_name);
                        let mut state = self.state.lock().await;
                        *state = ConnectionState::Ready;
                        Ok(true)
                    } else {
                        warn!("设备 {} 拒绝握手", device_name);
                        let mut state = self.state.lock().await;
                        *state = ConnectionState::Error("握手被拒绝".to_string());
                        Ok(false)
                    }
                }
                _ => {
                    error!("收到意外的握手响应消息");
                    let mut state = self.state.lock().await;
                    *state = ConnectionState::Error("握手协议错误".to_string());
                    Err(anyhow!("握手协议错误"))
                }
            }
        } else {
            error!("握手超时或连接断开");
            let mut state = self.state.lock().await;
            *state = ConnectionState::Error("握手超时".to_string());
            Err(anyhow!("握手超时"))
        }
    }
    
    // 处理握手请求（作为服务端）
    pub async fn handle_handshake(&self, local_device: &Device) -> Result<()> {
        info!("处理来自设备 {} 的握手请求", self.device.name);
        
        if let Some(message) = self.receive_message().await? {
            match message {
                P2PMessage::HandshakeRequest { device_name, device_id: _, protocol_version } => {
                    info!("收到来自 {} 的握手请求 (协议版本: {})", device_name, protocol_version);
                    
                    // 检查协议版本兼容性
                    let accepted = protocol_version == "1.0.0";
                    
                    let handshake_response = P2PMessage::HandshakeResponse {
                        device_name: local_device.name.clone(),
                        device_id: local_device.id.clone(),
                        protocol_version: "1.0.0".to_string(),
                        accepted,
                    };
                    
                    self.send_message(&handshake_response).await?;
                    
                    if accepted {
                        let mut state = self.state.lock().await;
                        *state = ConnectionState::Ready;
                        info!("握手完成，连接就绪");
                    } else {
                        let mut state = self.state.lock().await;
                        *state = ConnectionState::Error("协议版本不兼容".to_string());
                        return Err(anyhow!("协议版本不兼容"));
                    }
                }
                _ => {
                    error!("收到非握手请求消息");
                    return Err(anyhow!("握手协议错误"));
                }
            }
        }
        
        Ok(())
    }
    
    // 发送消息
    pub async fn send_message(&self, message: &P2PMessage) -> Result<()> {
        let serialized = serde_json::to_vec(message)?;
        let length = serialized.len() as u32;
        
        let mut stream = self.stream.lock().await;
        
        // 发送消息长度（4字节大端序）
        stream.write_all(&length.to_be_bytes()).await?;
        
        // 发送消息内容
        stream.write_all(&serialized).await?;
        stream.flush().await?;
        
        debug!("发送消息: {:?}", message);
        Ok(())
    }
    
    // 接收消息
    pub async fn receive_message(&self) -> Result<Option<P2PMessage>> {
        let mut stream = self.stream.lock().await;
        
        // 读取消息长度（4字节大端序）
        let mut length_bytes = [0u8; 4];
        match stream.read_exact(&mut length_bytes).await {
            Ok(_) => {},
            Err(e) if e.kind() == tokio::io::ErrorKind::UnexpectedEof => {
                return Ok(None); // 连接断开
            }
            Err(e) => return Err(anyhow!("读取消息长度失败: {}", e)),
        }
        
        let length = u32::from_be_bytes(length_bytes) as usize;
        
        // 限制消息大小（防止内存攻击）
        if length > 1024 * 1024 * 100 { // 100MB 限制
            return Err(anyhow!("消息过大: {} 字节", length));
        }
        
        // 读取消息内容
        let mut buffer = vec![0u8; length];
        stream.read_exact(&mut buffer).await?;
        
        // 反序列化消息
        let message: P2PMessage = serde_json::from_slice(&buffer)?;
        debug!("接收消息: {:?}", message);
        
        Ok(Some(message))
    }
    
    // 获取连接状态
    pub async fn get_state(&self) -> ConnectionState {
        let state = self.state.lock().await;
        state.clone()
    }
    
    // 关闭连接
    pub async fn disconnect(&self, reason: &str) {
        info!("断开与设备 {} 的连接: {}", self.device.name, reason);
        
        // 发送断开消息
        let disconnect_msg = P2PMessage::Disconnect {
            reason: reason.to_string(),
        };
        
        if let Err(e) = self.send_message(&disconnect_msg).await {
            warn!("发送断开消息失败: {}", e);
        }
        
        // 更新状态
        let mut state = self.state.lock().await;
        *state = ConnectionState::Disconnected;
    }
}

// TCP 连接管理器
pub struct TcpConnectionManager {
    local_device: Device,
    connections: Arc<Mutex<HashMap<String, Arc<P2PConnection>>>>,
    listener: Option<Arc<TokioTcpListener>>,
    listen_port: u16,
}

impl TcpConnectionManager {
    pub fn new(local_device: Device, listen_port: u16) -> Self {
        Self {
            local_device,
            connections: Arc::new(Mutex::new(HashMap::new())),
            listener: None,
            listen_port,
        }
    }
    
    // 启动 TCP 监听器
    pub async fn start_listener(&mut self) -> Result<()> {
        let addr = format!("0.0.0.0:{}", self.listen_port);
        let listener = TokioTcpListener::bind(&addr).await?;
        
        info!("TCP 监听器启动在 {}", addr);
        
        self.listener = Some(Arc::new(listener));
        
        // 启动接受连接的任务
        if let Some(listener) = &self.listener {
            let listener_clone = listener.clone();
            let local_device = self.local_device.clone();
            let connections = self.connections.clone();
            
            tokio::spawn(async move {
                Self::accept_connections(listener_clone, local_device, connections).await;
            });
        }
        
        Ok(())
    }
    
    // 接受传入的连接
    async fn accept_connections(
        listener: Arc<TokioTcpListener>,
        local_device: Device,
        connections: Arc<Mutex<HashMap<String, Arc<P2PConnection>>>>,
    ) {
        loop {
            match listener.accept().await {
                Ok((stream, addr)) => {
                    info!("接受来自 {} 的连接", addr);
                    
                    // 创建临时设备信息（在握手后更新）
                    let temp_device = Device::new(
                        format!("Unknown-{}", addr.ip()),
                        addr.ip(),
                        addr.port(),
                    );
                    
                    let connection = Arc::new(P2PConnection::new(temp_device, stream));
                    let connection_clone = connection.clone();
                    let local_device_clone = local_device.clone();
                    let connections_clone = connections.clone();
                    
                    // 处理连接握手
                    tokio::spawn(async move {
                        if let Err(e) = connection_clone.handle_handshake(&local_device_clone).await {
                            error!("握手失败: {}", e);
                            return;
                        }
                        
                        // 握手成功，添加到连接管理器
                        let device_id = connection_clone.device.id.clone();
                        let mut connections = connections_clone.lock().await;
                        connections.insert(device_id, connection_clone);
                        
                        info!("新连接已建立并添加到管理器");
                    });
                }
                Err(e) => {
                    error!("接受连接失败: {}", e);
                    tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
                }
            }
        }
    }
    
    // 连接到远程设备
    pub async fn connect_to_device(&self, device: &Device) -> Result<Arc<P2PConnection>> {
        info!("尝试连接到设备: {} ({}:{})", device.name, device.ip, device.port);
        
        let addr = SocketAddr::new(device.ip, device.port);
        let stream = TokioTcpStream::connect(addr).await?;
        
        let connection = Arc::new(P2PConnection::new(device.clone(), stream));
        
        // 执行握手
        if !connection.perform_handshake(&self.local_device).await? {
            return Err(anyhow!("握手失败"));
        }
        
        // 添加到连接管理器
        {
            let mut connections = self.connections.lock().await;
            connections.insert(device.id.clone(), connection.clone());
        }
        
        info!("成功连接到设备: {}", device.name);
        Ok(connection)
    }
    
    // 获取连接
    pub async fn get_connection(&self, device_id: &str) -> Option<Arc<P2PConnection>> {
        let connections = self.connections.lock().await;
        connections.get(device_id).cloned()
    }
    
    // 获取所有连接的设备
    pub async fn get_connected_devices(&self) -> Vec<Device> {
        let connections = self.connections.lock().await;
        connections.values()
            .map(|conn| conn.device.clone())
            .collect()
    }
    
    // 断开连接
    pub async fn disconnect_device(&self, device_id: &str, reason: &str) -> Result<()> {
        if let Some(connection) = self.get_connection(device_id).await {
            connection.disconnect(reason).await;
            
            // 从连接管理器中移除
            let mut connections = self.connections.lock().await;
            connections.remove(device_id);
        }
        
        Ok(())
    }
    
    // 清理断开的连接
    pub async fn cleanup_disconnected(&self) {
        let mut to_remove = Vec::new();
        
        {
            let connections = self.connections.lock().await;
            for (device_id, connection) in connections.iter() {
                match connection.get_state().await {
                    ConnectionState::Disconnected | ConnectionState::Error(_) => {
                        to_remove.push(device_id.clone());
                    }
                    _ => {}
                }
            }
        }
        
        // 移除断开的连接
        if !to_remove.is_empty() {
            let mut connections = self.connections.lock().await;
            for device_id in to_remove {
                connections.remove(&device_id);
                info!("清理断开的连接: {}", device_id);
            }
        }
    }
}
