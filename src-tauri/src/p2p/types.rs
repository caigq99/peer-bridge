use serde::{Deserialize, Serialize};
use std::net::IpAddr;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub ip: IpAddr,
    pub port: u16,
    pub status: ConnectionStatus,
    pub capabilities: Vec<String>,
    pub last_seen: u64, // Unix timestamp
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[derive(Default)]
pub enum ConnectionStatus {
    Online,
    #[default]
    Offline,
    Connecting,
    Connected,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileInfo {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub checksum: String,
    pub file_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferProgress {
    pub session_id: String,
    pub file_name: String,
    pub total_size: u64,
    pub transferred_size: u64,
    pub speed: f64, // bytes per second
    pub eta: u64,   // estimated time remaining in seconds
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum P2PMessage {
    // 设备发现协议
    DeviceAnnouncement {
        device_info: Device,
    },
    DeviceDiscovery,
    
    // 连接协议
    ConnectionRequest {
        device_id: String,
        sender_info: Device,
    },
    ConnectionResponse {
        accepted: bool,
        device_id: String,
        session_key: Option<String>,
    },
    
    // 文件传输协议
    FileTransferRequest {
        session_id: String,
        files: Vec<FileInfo>,
        sender_id: String,
    },
    FileTransferResponse {
        session_id: String,
        accepted: bool,
        reason: Option<String>,
    },
    FileChunk {
        session_id: String,
        chunk_index: u32,
        total_chunks: u32,
        data: Vec<u8>,
        checksum: String,
    },
    ChunkAck {
        session_id: String,
        chunk_index: u32,
        received: bool,
    },
    TransferComplete {
        session_id: String,
        file_checksum: String,
        success: bool,
    },
    
    // 控制协议
    PauseTransfer {
        session_id: String,
    },
    ResumeTransfer {
        session_id: String,
    },
    CancelTransfer {
        session_id: String,
    },
    
    // 心跳协议
    Heartbeat {
        device_id: String,
        timestamp: u64,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferSession {
    pub id: String,
    pub sender_id: String,
    pub receiver_id: String,
    pub files: Vec<FileInfo>,
    pub status: TransferStatus,
    pub progress: TransferProgress,
    pub created_at: u64,
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TransferStatus {
    Pending,
    InProgress,
    Paused,
    Completed,
    Failed,
    Cancelled,
}


impl Device {
    pub fn new(name: String, ip: IpAddr, port: u16) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            name,
            ip,
            port,
            status: ConnectionStatus::Online,
            capabilities: vec!["file_transfer".to_string(), "p2p".to_string()],
            last_seen: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        }
    }
    
    pub fn is_online(&self) -> bool {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        
        now - self.last_seen < 30 // 30秒内算在线
    }
    
    pub fn update_last_seen(&mut self) {
        self.last_seen = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
    }
}
