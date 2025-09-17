use super::types::*;
use super::discovery::{DeviceDiscoveryService, DiscoveryEvent};
use super::connection::TcpConnectionManager;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{mpsc, RwLock, Mutex};
use log::{info, warn, error, debug};
use anyhow::Result;

pub struct P2PNetworkManager {
    discovery_service: DeviceDiscoveryService,
    connected_devices: Arc<RwLock<HashMap<String, Device>>>,
    transfer_sessions: Arc<RwLock<HashMap<String, TransferSession>>>,
    event_tx: mpsc::UnboundedSender<NetworkEvent>,
    event_rx: Arc<Mutex<mpsc::UnboundedReceiver<NetworkEvent>>>,
    tcp_manager: Option<Arc<Mutex<TcpConnectionManager>>>,
}

#[derive(Debug, Clone)]
pub enum NetworkEvent {
    DeviceDiscovered(Device),
    DeviceConnected(String),
    DeviceDisconnected(String),
    TransferStarted(String),
    TransferProgress(TransferProgress),
    TransferCompleted(String),
    TransferFailed(String, String),
}

impl P2PNetworkManager {
    pub fn new(device_name: String, port: u16) -> Self {
        let discovery_service = DeviceDiscoveryService::new(device_name, port);
        let (event_tx, event_rx) = mpsc::unbounded_channel();
        
        Self {
            discovery_service,
            connected_devices: Arc::new(RwLock::new(HashMap::new())),
            transfer_sessions: Arc::new(RwLock::new(HashMap::new())),
            event_tx,
            event_rx: Arc::new(Mutex::new(event_rx)),
            tcp_manager: None,
        }
    }
    
    pub async fn start(&mut self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        info!("启动P2P网络管理器");
        
        // 初始化TCP连接管理器
        let local_device = self.discovery_service.get_local_device();
        let mut tcp_manager = TcpConnectionManager::new(local_device.clone(), local_device.port);
        
        // 启动TCP监听器
        if let Err(e) = tcp_manager.start_listener().await {
            error!("TCP监听器启动失败: {}", e);
            return Err(e.into());
        }
        
        self.tcp_manager = Some(Arc::new(Mutex::new(tcp_manager)));
        
        // 设置发现服务事件处理
        let (discovery_tx, mut discovery_rx) = mpsc::unbounded_channel();
        self.discovery_service.set_event_sender(discovery_tx);
        
        // 启动设备发现服务
        self.discovery_service.start().await?;
        
        // 处理设备发现事件
        let event_sender = self.event_tx.clone();
        tokio::spawn(async move {
            while let Some(event) = discovery_rx.recv().await {
                match event {
                    DiscoveryEvent::DeviceFound(device) => {
                        info!("网络管理器: 发现设备 {}", device.name);
                        let _ = event_sender.send(NetworkEvent::DeviceDiscovered(device));
                    }
                    DiscoveryEvent::DeviceUpdated(device) => {
                        debug!("网络管理器: 设备更新 {}", device.name);
                        let _ = event_sender.send(NetworkEvent::DeviceDiscovered(device));
                    }
                    DiscoveryEvent::DeviceLost(device_id) => {
                        info!("网络管理器: 设备离线 {}", device_id);
                        let _ = event_sender.send(NetworkEvent::DeviceDisconnected(device_id));
                    }
                }
            }
        });
        
        info!("P2P网络管理器启动完成");
        Ok(())
    }
    
    pub fn get_local_device(&self) -> &Device {
        self.discovery_service.get_local_device()
    }
    
    pub async fn get_discovered_devices(&self) -> Vec<Device> {
        self.discovery_service.get_discovered_devices()
    }
    
    pub async fn connect_to_device(&self, device_id: &str) -> Result<bool, String> {
        info!("尝试连接到设备: {}", device_id);
        
        let devices = self.discovery_service.get_discovered_devices();
        let device = devices.iter().find(|d| d.id == device_id);
        
        match device {
            Some(device) => {
                if let Some(tcp_manager) = &self.tcp_manager {
                    let tcp_manager = tcp_manager.lock().await;
                    
                    match tcp_manager.connect_to_device(device).await {
                        Ok(_connection) => {
                            // 添加到已连接设备列表
                            let mut connected = self.connected_devices.write().await;
                            connected.insert(device_id.to_string(), device.clone());
                            drop(connected);
                            
                            let _ = self.event_tx.send(NetworkEvent::DeviceConnected(device_id.to_string()));
                            info!("成功连接到设备: {}", device.name);
                            Ok(true)
                        }
                        Err(e) => {
                            error!("连接设备失败: {}", e);
                            Err(format!("连接设备失败: {}", e))
                        }
                    }
                } else {
                    Err("TCP连接管理器未初始化".to_string())
                }
            }
            None => {
                warn!("未找到设备: {}", device_id);
                Err(format!("Device {} not found", device_id))
            }
        }
    }
    
    pub async fn disconnect_from_device(&self, device_id: &str) -> Result<(), String> {
        info!("断开与设备的连接: {}", device_id);
        
        // 使用TCP连接管理器断开连接
        if let Some(tcp_manager) = &self.tcp_manager {
            let tcp_manager = tcp_manager.lock().await;
            if let Err(e) = tcp_manager.disconnect_device(device_id, "用户请求断开").await {
                warn!("断开TCP连接失败: {}", e);
            }
        }
        
        let mut connected = self.connected_devices.write().await;
        if connected.remove(device_id).is_some() {
            drop(connected);
            let _ = self.event_tx.send(NetworkEvent::DeviceDisconnected(device_id.to_string()));
            Ok(())
        } else {
            Err(format!("Device {} was not connected", device_id))
        }
    }
    
    pub async fn get_connected_devices(&self) -> Vec<Device> {
        let connected = self.connected_devices.read().await;
        connected.values().cloned().collect()
    }
    
    pub async fn start_file_transfer(
        &self, 
        target_device_id: &str, 
        files: Vec<FileInfo>
    ) -> Result<String, String> {
        info!("开始文件传输到设备: {}", target_device_id);
        
        let connected = self.connected_devices.read().await;
        if !connected.contains_key(target_device_id) {
            return Err("Target device not connected".to_string());
        }
        drop(connected);
        
        let session_id = uuid::Uuid::new_v4().to_string();
        let local_device = self.get_local_device();
        
        // 创建传输会话
        let progress = TransferProgress {
            session_id: session_id.clone(),
            file_name: files.first().map(|f| f.name.clone()).unwrap_or_default(),
            total_size: files.iter().map(|f| f.size).sum(),
            transferred_size: 0,
            speed: 0.0,
            eta: 0,
        };
        
        let session = TransferSession {
            id: session_id.clone(),
            sender_id: local_device.id.clone(),
            receiver_id: target_device_id.to_string(),
            files,
            status: TransferStatus::Pending,
            progress,
            created_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
            updated_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        };
        
        let mut sessions = self.transfer_sessions.write().await;
        sessions.insert(session_id.clone(), session);
        drop(sessions);
        
        let _ = self.event_tx.send(NetworkEvent::TransferStarted(session_id.clone()));
        
        // 模拟文件传输过程
        self.simulate_file_transfer(session_id.clone()).await;
        
        Ok(session_id)
    }
    
    async fn simulate_file_transfer(&self, session_id: String) {
        let transfer_tx = self.event_tx.clone();
        let sessions = self.transfer_sessions.clone();
        
        tokio::spawn(async move {
            // 模拟传输进度
            for i in 1..=10 {
                tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
                
                if let Some(mut session) = {
                    let mut sessions_guard = sessions.write().await;
                    sessions_guard.get_mut(&session_id).cloned()
                } {
                    session.progress.transferred_size = (session.progress.total_size * i as u64) / 10;
                    session.progress.speed = 1024.0 * 1024.0; // 1MB/s
                    session.progress.eta = (10 - i) as u64;
                    session.status = TransferStatus::InProgress;
                    session.updated_at = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_secs();
                    
                    let mut sessions_guard = sessions.write().await;
                    sessions_guard.insert(session_id.clone(), session.clone());
                    drop(sessions_guard);
                    
                    let _ = transfer_tx.send(NetworkEvent::TransferProgress(session.progress));
                }
            }
            
            // 传输完成
            if let Some(mut session) = {
                let mut sessions_guard = sessions.write().await;
                sessions_guard.get_mut(&session_id).cloned()
            } {
                session.status = TransferStatus::Completed;
                session.updated_at = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs();
                
                let mut sessions_guard = sessions.write().await;
                sessions_guard.insert(session_id.clone(), session);
                drop(sessions_guard);
                
                let _ = transfer_tx.send(NetworkEvent::TransferCompleted(session_id));
            }
        });
    }
    
    pub async fn get_transfer_sessions(&self) -> Vec<TransferSession> {
        let sessions = self.transfer_sessions.read().await;
        sessions.values().cloned().collect()
    }
    
    pub async fn get_transfer_progress(&self, session_id: &str) -> Option<TransferProgress> {
        let sessions = self.transfer_sessions.read().await;
        sessions.get(session_id).map(|s| s.progress.clone())
    }
    
    pub fn get_event_receiver(&self) -> Arc<Mutex<mpsc::UnboundedReceiver<NetworkEvent>>> {
        self.event_rx.clone()
    }
}
