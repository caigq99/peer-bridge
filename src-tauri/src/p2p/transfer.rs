use crate::p2p::types::{Device, TransferSession, TransferProgress, TransferStatus, FileInfo};
use crate::p2p::connection::{P2PConnection, P2PMessage};
use crate::p2p::security::{SecurityManager, utils};
use crate::p2p::performance::{PerformanceManager, TransferOptimization};
use crate::p2p::error_handling::ErrorHandlingManager;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{Mutex, mpsc};
use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use log::{info, warn, error, debug};
use anyhow::{Result, anyhow};
use uuid::Uuid;
use sha2::{Sha256, Digest};
use std::path::{Path, PathBuf};

// 文件传输配置
const CHUNK_SIZE: usize = 64 * 1024; // 64KB 分块大小
const MAX_CONCURRENT_TRANSFERS: usize = 3; // 最大并发传输数
const TRANSFER_TIMEOUT_SECS: u64 = 300; // 传输超时时间（5分钟）

// 文件传输引擎
pub struct FileTransferEngine {
    local_device: Device,
    active_sessions: Arc<Mutex<HashMap<String, Arc<ActiveTransferSession>>>>,
    event_tx: mpsc::UnboundedSender<TransferEvent>,
    security_manager: Arc<SecurityManager>,
    performance_manager: Arc<PerformanceManager>,
    error_handler: Arc<ErrorHandlingManager>,
}

// 活跃的传输会话
pub struct ActiveTransferSession {
    pub session: TransferSession,
    pub connection: Arc<P2PConnection>,
    // 文件句柄由于不能 Clone，改用路径存储
    pub file_paths: Vec<String>,
    pub chunk_status: Vec<bool>, // 记录每个chunk的状态
    pub cancel_flag: Arc<Mutex<bool>>,
    pub encryption_enabled: bool, // 是否启用加密
}

// 传输事件
#[derive(Debug, Clone)]
pub enum TransferEvent {
    SessionStarted(String),
    ProgressUpdate(TransferProgress),
    SessionCompleted(String),
    SessionFailed(String, String),
    SessionCancelled(String),
}

impl FileTransferEngine {
    pub fn new(local_device: Device) -> (Self, mpsc::UnboundedReceiver<TransferEvent>) {
        let (event_tx, event_rx) = mpsc::unbounded_channel();
        let security_manager = Arc::new(SecurityManager::new(local_device.id.clone()));
        let performance_manager = Arc::new(PerformanceManager::new(
            10 * 1024 * 1024, // 默认10MB/s带宽限制
            MAX_CONCURRENT_TRANSFERS, // 最大并发传输数
        ));
        let error_handler = Arc::new(ErrorHandlingManager::new());
        
        (Self {
            local_device,
            active_sessions: Arc::new(Mutex::new(HashMap::new())),
            event_tx,
            security_manager,
            performance_manager,
            error_handler,
        }, event_rx)
    }
    
    // 开始文件传输（发送方）
    pub async fn start_file_transfer(
        &self,
        connection: Arc<P2PConnection>,
        files: Vec<FileInfo>,
        _target_directory: PathBuf,
        enable_encryption: bool,
    ) -> Result<String> {
        let session_id = Uuid::new_v4().to_string();
        info!("开始文件传输会话: {}", session_id);
        
        // 验证文件
        self.validate_files(&files).await?;
        
        // 创建传输会话
        let total_size = files.iter().map(|f| f.size).sum();
        let progress = TransferProgress {
            session_id: session_id.clone(),
            file_name: files.first().map(|f| f.name.clone()).unwrap_or_default(),
            total_size,
            transferred_size: 0,
            speed: 0.0,
            eta: 0,
        };
        
        let session = TransferSession {
            id: session_id.clone(),
            sender_id: self.local_device.id.clone(),
            receiver_id: connection.device.id.clone(),
            files: files.clone(),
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
        
        // 创建安全会话（如果启用加密）
        if enable_encryption {
            self.security_manager
                .create_session(session_id.clone(), connection.device.id.clone())
                .await?;
            info!("传输会话已启用加密");
        }
        
        // 发送传输请求给接收方
        let first_file = &session.files[0];
        let file_hash = self.calculate_file_hash(&PathBuf::from(&first_file.path)).await?;
        
        let transfer_request = P2PMessage::FileTransferRequest {
            session_id: session_id.clone(),
            file_name: first_file.name.clone(),
            file_size: first_file.size,
            file_hash,
            encrypted: enable_encryption,
        };
        
        connection.send_message(&transfer_request).await?;
        
        // 等待接收方响应
        if let Some(response) = connection.receive_message().await? {
            match response {
                P2PMessage::FileTransferResponse { accepted, reason, encryption_enabled, .. } => {
                    if accepted {
                        info!("接收方同意接收文件传输，加密: {}", encryption_enabled);
                        
                        // 创建活跃会话
                        let active_session = Arc::new(ActiveTransferSession {
                            session,
                            connection: connection.clone(),
                            file_paths: files.iter().map(|f| f.path.clone()).collect(),
                            chunk_status: vec![false; self.calculate_total_chunks(&files)],
                            cancel_flag: Arc::new(Mutex::new(false)),
                            encryption_enabled,
                        });
                        
                        // 添加到活跃会话列表
                        {
                            let mut sessions = self.active_sessions.lock().await;
                            sessions.insert(session_id.clone(), active_session.clone());
                        }
                        
                        // 启动传输任务
                        let engine_clone = self.clone_for_task();
                        tokio::spawn(async move {
                            engine_clone.execute_file_transfer(active_session).await;
                        });
                        
                        // 发送事件
                        let _ = self.event_tx.send(TransferEvent::SessionStarted(session_id.clone()));
                        
                        Ok(session_id)
                    } else {
                        let reason = reason.unwrap_or("未知原因".to_string());
                        error!("接收方拒绝文件传输: {}", reason);
                        Err(anyhow!("接收方拒绝文件传输: {}", reason))
                    }
                }
                _ => {
                    error!("收到意外的传输响应");
                    Err(anyhow!("收到意外的传输响应"))
                }
            }
        } else {
            error!("传输请求超时");
            Err(anyhow!("传输请求超时"))
        }
    }
    
    // 处理传入的文件传输请求（接收方）
    pub async fn handle_transfer_request(
        &self,
        connection: Arc<P2PConnection>,
        session_id: String,
        file_name: String,
        file_size: u64,
        file_hash: String,
        save_directory: PathBuf,
        enable_encryption: bool,
    ) -> Result<()> {
        info!("收到文件传输请求: {} ({})，加密: {}", file_name, file_size, enable_encryption);
        
        // 创建安全会话（如果需要）
        if enable_encryption {
            self.security_manager
                .create_session(session_id.clone(), connection.device.id.clone())
                .await?;
            info!("接收会话已启用加密");
        }
        
        // 检查存储空间和权限
        if !self.check_storage_capacity(&save_directory, file_size).await? {
            let response = P2PMessage::FileTransferResponse {
                session_id: session_id.clone(),
                accepted: false,
                reason: Some("存储空间不足".to_string()),
                encryption_enabled: false,
            };
            connection.send_message(&response).await?;
            return Err(anyhow!("存储空间不足"));
        }
        
        // 创建接收会话
        let file_info = FileInfo {
            name: file_name.clone(),
            path: save_directory.join(&file_name).to_string_lossy().to_string(),
            size: file_size,
            file_type: "application/octet-stream".to_string(),
            checksum: file_hash.clone(),
        };
        
        let progress = TransferProgress {
            session_id: session_id.clone(),
            file_name: file_name.clone(),
            total_size: file_size,
            transferred_size: 0,
            speed: 0.0,
            eta: 0,
        };
        
        let session = TransferSession {
            id: session_id.clone(),
            sender_id: connection.device.id.clone(),
            receiver_id: self.local_device.id.clone(),
            files: vec![file_info.clone()],
            status: TransferStatus::InProgress,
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
        
        // 发送接受响应
        let response = P2PMessage::FileTransferResponse {
            session_id: session_id.clone(),
            accepted: true,
            reason: None,
            encryption_enabled: enable_encryption,
        };
        connection.send_message(&response).await?;
        
        // 创建活跃会话
        let total_chunks = file_size.div_ceil(CHUNK_SIZE as u64);
        let active_session = Arc::new(ActiveTransferSession {
            session,
            connection: connection.clone(),
            file_paths: vec![file_info.path.clone()],
            chunk_status: vec![false; total_chunks as usize],
            cancel_flag: Arc::new(Mutex::new(false)),
            encryption_enabled: enable_encryption,
        });
        
        // 添加到活跃会话列表
        {
            let mut sessions = self.active_sessions.lock().await;
            sessions.insert(session_id.clone(), active_session.clone());
        }
        
        // 启动接收任务
        let engine_clone = self.clone_for_task();
        tokio::spawn(async move {
            engine_clone.execute_file_receive(active_session, file_hash).await;
        });
        
        // 发送事件
        let _ = self.event_tx.send(TransferEvent::SessionStarted(session_id));
        
        Ok(())
    }
    
    // 执行文件传输（发送方）
    async fn execute_file_transfer(&self, session: Arc<ActiveTransferSession>) {
        let session_id = session.session.id.clone();
        info!("执行文件传输: {}", session_id);
        
        // 获取传输优化参数
        let optimization = self.performance_manager.optimize_transfer_parameters().await;
        info!("使用优化参数 - 块大小: {}KB, 并发数: {}, 启用压缩: {}", 
              optimization.optimal_chunk_size / 1024, 
              optimization.recommended_concurrent_transfers, 
              optimization.use_compression);
        
        let start_time = std::time::Instant::now();
        let mut total_transferred = 0u64;
        
        // 申请传输槽位
        if let Err(e) = self.performance_manager.concurrent_manager()
            .acquire_transfer_slot(session_id.clone()).await {
            error!("获取传输槽位失败: {}", e);
            self.complete_transfer(&session, false, format!("获取传输槽位失败: {}", e)).await;
            return;
        }
        
        // 创建断点续传状态
        let total_size = session.session.files.iter().map(|f| f.size).sum();
        let file_hash = match self.calculate_file_hash(&PathBuf::from(&session.session.files[0].path)).await {
            Ok(hash) => hash,
            Err(e) => {
                error!("计算文件哈希失败: {}", e);
                self.complete_transfer(&session, false, format!("计算文件哈希失败: {}", e)).await;
                self.performance_manager.concurrent_manager().release_transfer_slot(&session_id).await;
                return;
            }
        };
        
        if let Err(e) = self.performance_manager.resume_manager()
            .create_transfer_state(
                session_id.clone(),
                session.session.files[0].path.clone(),
                total_size,
                optimization.optimal_chunk_size,
                file_hash,
            ).await {
            warn!("创建断点续传状态失败: {}", e);
        }
        
        for file_info in session.session.files.iter() {
            // 检查取消标志
            if *session.cancel_flag.lock().await {
                info!("文件传输被取消: {}", session_id);
                self.complete_transfer(&session, false, "传输被取消".to_string()).await;
                return;
            }
            
            // 打开文件
            let file_path = PathBuf::from(&file_info.path);
            let mut file = match File::open(&file_path).await {
                Ok(f) => f,
                Err(e) => {
                    error!("打开文件失败 {}: {}", file_path.display(), e);
                    self.complete_transfer(&session, false, format!("打开文件失败: {}", e)).await;
                    return;
                }
            };
            
            // 分块传输文件（使用优化块大小）
            let mut chunk_id = 0u32;
            let chunk_size = optimization.optimal_chunk_size;
            let total_chunks = file_info.size.div_ceil(chunk_size as u64);
            let mut buffer = vec![0u8; chunk_size];
            let chunk_start_time = std::time::Instant::now();
            
            loop {
                let bytes_read = match file.read(&mut buffer).await {
                    Ok(0) => break, // 文件读完
                    Ok(n) => n,
                    Err(e) => {
                        error!("读取文件失败: {}", e);
                        self.complete_transfer(&session, false, format!("读取文件失败: {}", e)).await;
                        return;
                    }
                };
                
                // 带宽控制 - 检查是否可以发送数据
                while !self.performance_manager.bandwidth_manager().can_send(bytes_read as u64).await {
                    tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
                    
                    // 检查取消标志
                    if *session.cancel_flag.lock().await || 
                       self.performance_manager.concurrent_manager().is_transfer_cancelled(&session_id).await {
                        info!("传输被取消: {}", session_id);
                        self.performance_manager.concurrent_manager().release_transfer_slot(&session_id).await;
                        self.complete_transfer(&session, false, "传输被取消".to_string()).await;
                        return;
                    }
                }
                
                // 根据是否启用加密选择传输方式
                let chunk_message = if session.encryption_enabled {
                    // 加密传输
                    match self.security_manager.encrypt_data(&session_id, &buffer[..bytes_read]).await {
                        Ok(encrypted_packet) => {
                            let encoded_data = match utils::encode_encrypted_packet(&encrypted_packet) {
                                Ok(data) => data,
                                Err(e) => {
                                    error!("编码加密数据失败: {}", e);
                                    self.complete_transfer(&session, false, format!("编码加密数据失败: {}", e)).await;
                                    return;
                                }
                            };
                            
                            // 计算数据签名
                            let signature = match self.security_manager.sign_data(&buffer[..bytes_read]) {
                                Ok(sig) => sig,
                                Err(e) => {
                                    error!("计算数据签名失败: {}", e);
                                    self.complete_transfer(&session, false, format!("计算数据签名失败: {}", e)).await;
                                    return;
                                }
                            };
                            
                            P2PMessage::EncryptedFileChunk {
                                session_id: session_id.clone(),
                                chunk_id,
                                total_chunks: total_chunks as u32,
                                encrypted_data: encoded_data,
                                signature,
                            }
                        }
                        Err(e) => {
                            error!("加密数据失败: {}", e);
                            self.complete_transfer(&session, false, format!("加密数据失败: {}", e)).await;
                            return;
                        }
                    }
                } else {
                    // 普通传输
                    let checksum = self.calculate_chunk_checksum(&buffer[..bytes_read]);
                    P2PMessage::FileChunk {
                        session_id: session_id.clone(),
                        chunk_id,
                        total_chunks: total_chunks as u32,
                        data: buffer[..bytes_read].to_vec(),
                        checksum,
                    }
                };
                
                if let Err(e) = session.connection.send_message(&chunk_message).await {
                    error!("发送文件块失败: {}", e);
                    self.performance_manager.record_error().await;
                    self.performance_manager.concurrent_manager().release_transfer_slot(&session_id).await;
                    self.complete_transfer(&session, false, format!("发送文件块失败: {}", e)).await;
                    return;
                }
                
                // 记录带宽使用
                self.performance_manager.bandwidth_manager().record_sent(bytes_read as u64).await;
                self.performance_manager.concurrent_manager().update_transfer_progress(&session_id, bytes_read as u64).await;
                
                // 等待确认（测量延迟）
                let ack_start_time = std::time::Instant::now();
                if let Some(ack) = session.connection.receive_message().await.unwrap_or(None) {
                    let latency = ack_start_time.elapsed().as_millis() as f64;
                    
                    match ack {
                        P2PMessage::ChunkAck { chunk_id: ack_chunk_id, success, verification_hash, .. } => {
                            if ack_chunk_id == chunk_id && success {
                                // 验证哈希（如果提供）
                                if let Some(hash) = verification_hash {
                                    if !self.security_manager.verify_data_integrity(&buffer[..bytes_read], &hash).unwrap_or(false) {
                                        warn!("数据完整性验证失败: chunk {}", chunk_id);
                                        self.performance_manager.record_error().await;
                                    }
                                }
                                
                                total_transferred += bytes_read as u64;
                                
                                // 记录性能统计
                                let chunk_elapsed = chunk_start_time.elapsed().as_secs_f64();
                                let transfer_speed = if chunk_elapsed > 0.0 {
                                    bytes_read as f64 / chunk_elapsed
                                } else {
                                    0.0
                                };
                                
                                self.performance_manager.update_stats(bytes_read as u64, 0, latency).await;
                                
                                // 记录自适应性能数据
                                self.performance_manager.adaptive_chunk_manager()
                                    .record_performance(chunk_size, transfer_speed, latency, 0.0).await;
                                
                                // 标记块为已传输
                                if let Err(e) = self.performance_manager.resume_manager()
                                    .mark_chunk_transferred(&session_id, chunk_id).await {
                                    warn!("标记块传输状态失败: {}", e);
                                }
                                
                                // 更新进度
                                self.update_progress(&session, total_transferred, start_time.elapsed()).await;
                            } else {
                                error!("文件块确认失败: chunk {}", chunk_id);
                                self.performance_manager.record_error().await;
                                // 记录失败性能样本
                                self.performance_manager.adaptive_chunk_manager()
                                    .record_performance(chunk_size, 0.0, latency, 1.0).await;
                                self.performance_manager.concurrent_manager().release_transfer_slot(&session_id).await;
                                self.complete_transfer(&session, false, "文件块确认失败".to_string()).await;
                                return;
                            }
                        }
                        _ => {
                            error!("收到意外的确认消息");
                            self.performance_manager.record_error().await;
                            self.performance_manager.concurrent_manager().release_transfer_slot(&session_id).await;
                            self.complete_transfer(&session, false, "协议错误".to_string()).await;
                            return;
                        }
                    }
                } else {
                    error!("等待确认超时: chunk {}", chunk_id);
                    self.performance_manager.record_error().await;
                    self.performance_manager.concurrent_manager().release_transfer_slot(&session_id).await;
                    self.complete_transfer(&session, false, "等待确认超时".to_string()).await;
                    return;
                }
                
                chunk_id += 1;
            }
        }
        
        // 计算最终文件哈希
        let final_hash = if session.encryption_enabled {
            // 如果启用加密，计算所有文件的综合哈希
            let mut combined_data = Vec::new();
            for file_info in &session.session.files {
                let file_path = PathBuf::from(&file_info.path);
                let file_data = tokio::fs::read(&file_path).await.unwrap_or_default();
                combined_data.extend(file_data);
            }
            Some(self.calculate_chunk_checksum(&combined_data))
        } else {
            None
        };
        
        // 发送传输完成消息
        let complete_message = P2PMessage::TransferComplete {
            session_id: session_id.clone(),
            success: true,
            total_chunks: session.chunk_status.len() as u32,
            final_hash,
        };
        
        if let Err(e) = session.connection.send_message(&complete_message).await {
            error!("发送传输完成消息失败: {}", e);
            self.complete_transfer(&session, false, format!("发送完成消息失败: {}", e)).await;
            return;
        }
        
        info!("文件传输完成: {}", session_id);
        
        // 释放传输槽位
        self.performance_manager.concurrent_manager().release_transfer_slot(&session_id).await;
        
        // 保存断点续传状态到文件
        let state_file_path = format!("/tmp/{}_transfer_state.json", session_id);
        if let Err(e) = self.performance_manager.resume_manager()
            .save_state_to_file(&session_id, &state_file_path).await {
            warn!("保存断点续传状态失败: {}", e);
        }
        
        self.complete_transfer(&session, true, "传输成功".to_string()).await;
    }
    
    // 执行文件接收（接收方）
    async fn execute_file_receive(&self, session: Arc<ActiveTransferSession>, expected_hash: String) {
        let session_id = session.session.id.clone();
        info!("执行文件接收: {}", session_id);
        
        let file_info = &session.session.files[0];
        let file_path = PathBuf::from(&file_info.path);
        
        // 创建输出文件
        let mut output_file = match File::create(&file_path).await {
            Ok(f) => f,
            Err(e) => {
                error!("创建输出文件失败: {}", e);
                self.complete_transfer(&session, false, format!("创建输出文件失败: {}", e)).await;
                return;
            }
        };
        
        let start_time = std::time::Instant::now();
        let mut total_received = 0u64;
        let mut received_chunks = HashMap::new();
        
        // 接收文件块
        loop {
            if let Some(message) = session.connection.receive_message().await.unwrap_or(None) {
                match message {
                    // 加密文件块
                    P2PMessage::EncryptedFileChunk { session_id: msg_session_id, chunk_id, total_chunks, encrypted_data, signature } => {
                        if msg_session_id != session_id {
                            continue; // 忽略其他会话的消息
                        }
                        
                        debug!("接收加密文件块: {}/{}", chunk_id + 1, total_chunks);
                        
                        // 解码加密数据
                        let encrypted_packet = match utils::decode_encrypted_packet(&encrypted_data) {
                            Ok(packet) => packet,
                            Err(e) => {
                                warn!("解码加密数据失败: {}", e);
                                // 发送失败确认
                                let ack = P2PMessage::ChunkAck {
                                    session_id: session_id.clone(),
                                    chunk_id,
                                    success: false,
                                    verification_hash: None,
                                };
                                let _ = session.connection.send_message(&ack).await;
                                continue;
                            }
                        };
                        
                        // 解密数据
                        let data = match self.security_manager.decrypt_data(&session_id, &encrypted_packet).await {
                            Ok(plaintext) => plaintext,
                            Err(e) => {
                                warn!("解密数据失败: {}", e);
                                // 发送失败确认
                                let ack = P2PMessage::ChunkAck {
                                    session_id: session_id.clone(),
                                    chunk_id,
                                    success: false,
                                    verification_hash: None,
                                };
                                let _ = session.connection.send_message(&ack).await;
                                continue;
                            }
                        };
                        
                        // 验证数据签名
                        let signature_valid = self.security_manager
                            .verify_signature(&data, &signature, &session.connection.device.id)
                            .unwrap_or(false);
                        
                        if signature_valid {
                            // 存储数据块
                            received_chunks.insert(chunk_id, data.clone());
                            total_received += data.len() as u64;
                            
                            // 更新进度
                            self.update_progress(&session, total_received, start_time.elapsed()).await;
                            
                            debug!("加密文件块接收成功: {}/{}", chunk_id + 1, total_chunks);
                        } else {
                            warn!("数据签名验证失败: {}", chunk_id);
                        }
                        
                        // 计算验证哈希
                        let verification_hash = if signature_valid {
                            Some(self.calculate_chunk_checksum(&data))
                        } else {
                            None
                        };
                        
                        // 发送确认
                        let ack = P2PMessage::ChunkAck {
                            session_id: session_id.clone(),
                            chunk_id,
                            success: signature_valid,
                            verification_hash,
                        };
                        
                        if let Err(e) = session.connection.send_message(&ack).await {
                            error!("发送确认消息失败: {}", e);
                            self.complete_transfer(&session, false, format!("发送确认失败: {}", e)).await;
                            return;
                        }
                        
                        // 检查是否接收完所有块
                        if received_chunks.len() == total_chunks as usize {
                            break;
                        }
                    }
                    
                    // 普通文件块（向后兼容）
                    P2PMessage::FileChunk { session_id: msg_session_id, chunk_id, total_chunks, data, checksum } => {
                        if msg_session_id != session_id {
                            continue; // 忽略其他会话的消息
                        }
                        
                        // 验证数据完整性
                        let calculated_checksum = self.calculate_chunk_checksum(&data);
                        let success = calculated_checksum == checksum;
                        
                        if success {
                            // 存储数据块
                            received_chunks.insert(chunk_id, data.clone());
                            total_received += data.len() as u64;
                            
                            // 更新进度
                            self.update_progress(&session, total_received, start_time.elapsed()).await;
                            
                            debug!("接收文件块成功: {}/{}", chunk_id + 1, total_chunks);
                        } else {
                            warn!("文件块校验失败: {}", chunk_id);
                        }
                        
                        // 发送确认
                        let ack = P2PMessage::ChunkAck {
                            session_id: session_id.clone(),
                            chunk_id,
                            success,
                            verification_hash: if success { Some(calculated_checksum) } else { None },
                        };
                        
                        if let Err(e) = session.connection.send_message(&ack).await {
                            error!("发送确认消息失败: {}", e);
                            self.complete_transfer(&session, false, format!("发送确认失败: {}", e)).await;
                            return;
                        }
                        
                        // 检查是否接收完所有块
                        if received_chunks.len() == total_chunks as usize {
                            break;
                        }
                    }
                    P2PMessage::TransferComplete { success, final_hash, .. } => {
                        if success {
                            info!("发送方确认传输完成");
                            
                            // 验证最终哈希（如果提供）
                            if let Some(hash) = final_hash {
                                let mut combined_data = Vec::new();
                                for chunk_id in 0..received_chunks.len() {
                                    if let Some(data) = received_chunks.get(&(chunk_id as u32)) {
                                        combined_data.extend(data);
                                    }
                                }
                                let calculated_hash = self.calculate_chunk_checksum(&combined_data);
                                if calculated_hash != hash {
                                    warn!("最终数据哈希验证失败");
                                }
                            }
                        } else {
                            error!("发送方报告传输失败");
                            self.complete_transfer(&session, false, "发送方传输失败".to_string()).await;
                            return;
                        }
                        break;
                    }
                    _ => {
                        // 忽略其他消息
                    }
                }
            } else {
                error!("接收消息超时");
                self.complete_transfer(&session, false, "接收超时".to_string()).await;
                return;
            }
        }
        
        // 按顺序写入文件
        for chunk_id in 0..received_chunks.len() {
            if let Some(data) = received_chunks.get(&(chunk_id as u32)) {
                if let Err(e) = output_file.write_all(data).await {
                    error!("写入文件失败: {}", e);
                    self.complete_transfer(&session, false, format!("写入文件失败: {}", e)).await;
                    return;
                }
            } else {
                error!("文件块丢失: {}", chunk_id);
                self.complete_transfer(&session, false, "文件块丢失".to_string()).await;
                return;
            }
        }
        
        // 刷新文件
        if let Err(e) = output_file.flush().await {
            error!("刷新文件失败: {}", e);
            self.complete_transfer(&session, false, format!("刷新文件失败: {}", e)).await;
            return;
        }
        
        // 验证文件完整性
        let actual_hash = match self.calculate_file_hash(&file_path).await {
            Ok(hash) => hash,
            Err(e) => {
                error!("计算文件哈希失败: {}", e);
                self.complete_transfer(&session, false, format!("文件校验失败: {}", e)).await;
                return;
            }
        };
        
        if actual_hash != expected_hash {
            error!("文件完整性校验失败");
            // 删除损坏的文件
            let _ = tokio::fs::remove_file(&file_path).await;
            self.complete_transfer(&session, false, "文件完整性校验失败".to_string()).await;
            return;
        }
        
        info!("文件接收完成: {}", session_id);
        self.complete_transfer(&session, true, "接收成功".to_string()).await;
    }
    
    // 辅助方法
    async fn validate_files(&self, files: &[FileInfo]) -> Result<()> {
        for file in files {
            let path = Path::new(&file.path);
            if !path.exists() {
                return Err(anyhow!("文件不存在: {}", file.path));
            }
            
            let metadata = tokio::fs::metadata(path).await?;
            if metadata.len() != file.size {
                return Err(anyhow!("文件大小不匹配: {}", file.path));
            }
        }
        Ok(())
    }
    
    async fn check_storage_capacity(&self, directory: &Path, required_size: u64) -> Result<bool> {
        // 简单的存储空间检查实现
        // 在实际项目中，应该检查磁盘剩余空间
        if !directory.exists() {
            tokio::fs::create_dir_all(directory).await?;
        }
        
        // 假设有足够空间（简化实现）
        Ok(required_size < 10 * 1024 * 1024 * 1024) // 10GB 限制
    }
    
    fn calculate_total_chunks(&self, files: &[FileInfo]) -> usize {
        files.iter()
            .map(|f| f.size.div_ceil(CHUNK_SIZE as u64))
            .sum::<u64>() as usize
    }
    
    async fn calculate_file_hash(&self, file_path: &Path) -> Result<String> {
        let mut file = File::open(file_path).await?;
        let mut hasher = Sha256::new();
        let mut buffer = vec![0u8; 8192];
        
        loop {
            let bytes_read = file.read(&mut buffer).await?;
            if bytes_read == 0 {
                break;
            }
            hasher.update(&buffer[..bytes_read]);
        }
        
        Ok(format!("{:x}", hasher.finalize()))
    }
    
    fn calculate_chunk_checksum(&self, data: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(data);
        format!("{:x}", hasher.finalize())
    }
    
    async fn update_progress(&self, session: &Arc<ActiveTransferSession>, transferred: u64, elapsed: std::time::Duration) {
        let total_size = session.session.progress.total_size;
        let _progress = (transferred as f64 / total_size as f64 * 100.0) as u64;
        let speed = if elapsed.as_secs() > 0 {
            transferred as f64 / elapsed.as_secs() as f64
        } else {
            0.0
        };
        let eta = if speed > 0.0 {
            ((total_size - transferred) as f64 / speed) as u64
        } else {
            0
        };
        
        let progress_update = TransferProgress {
            session_id: session.session.id.clone(),
            file_name: session.session.progress.file_name.clone(),
            total_size,
            transferred_size: transferred,
            speed,
            eta,
        };
        
        let _ = self.event_tx.send(TransferEvent::ProgressUpdate(progress_update));
    }
    
    async fn complete_transfer(&self, session: &Arc<ActiveTransferSession>, success: bool, message: String) {
        let session_id = session.session.id.clone();
        
        // 从活跃会话中移除
        {
            let mut sessions = self.active_sessions.lock().await;
            sessions.remove(&session_id);
        }
        
        // 发送完成事件
        let event = if success {
            TransferEvent::SessionCompleted(session_id)
        } else {
            TransferEvent::SessionFailed(session_id, message)
        };
        
        let _ = self.event_tx.send(event);
    }
    
    // 取消传输
    pub async fn cancel_transfer(&self, session_id: &str) -> Result<()> {
        if let Some(session) = {
            let sessions = self.active_sessions.lock().await;
            sessions.get(session_id).cloned()
        } {
            {
                let mut cancel_flag = session.cancel_flag.lock().await;
                *cancel_flag = true;
            }
            
            // 发送取消事件
            let _ = self.event_tx.send(TransferEvent::SessionCancelled(session_id.to_string()));
            
            info!("传输已取消: {}", session_id);
            Ok(())
        } else {
            Err(anyhow!("传输会话不存在: {}", session_id))
        }
    }
    
    // 获取活跃传输列表
    pub async fn get_active_transfers(&self) -> Vec<TransferSession> {
        let sessions = self.active_sessions.lock().await;
        sessions.values()
            .map(|s| s.session.clone())
            .collect()
    }
    
    // 获取网络性能统计
    pub async fn get_network_stats(&self) -> crate::p2p::performance::NetworkStats {
        self.performance_manager.get_network_stats().await
    }
    
    // 获取传输优化建议
    pub async fn get_transfer_optimization(&self) -> TransferOptimization {
        self.performance_manager.optimize_transfer_parameters().await
    }
    
    // 执行定期维护
    pub async fn perform_maintenance(&self) {
        self.performance_manager.periodic_maintenance().await;
    }
    
    // 断点续传功能
    pub async fn resume_transfer(&self, state_file_path: &str) -> Result<String> {
        self.performance_manager.resume_manager()
            .load_state_from_file(state_file_path).await
    }
    
    // 获取错误统计
    pub async fn get_error_stats(&self) -> crate::p2p::error_handling::ErrorStats {
        self.error_handler.get_error_stats().await
    }
    
    // 获取错误历史
    pub async fn get_error_history(&self, limit: Option<usize>) -> Vec<crate::p2p::error_handling::ErrorRecord> {
        self.error_handler.get_error_history(limit).await
    }
    
    // 设置自动恢复
    pub async fn set_auto_recovery(&self, enabled: bool) {
        self.error_handler.interrupt_handler().set_auto_resume(enabled).await;
    }
    
    // 检测网络异常
    pub async fn detect_network_anomaly(&self) -> Option<String> {
        self.error_handler.anomaly_detector().detect_anomaly().await
    }
    
    fn clone_for_task(&self) -> Self {
        Self {
            local_device: self.local_device.clone(),
            active_sessions: self.active_sessions.clone(),
            event_tx: self.event_tx.clone(),
            security_manager: self.security_manager.clone(),
            performance_manager: self.performance_manager.clone(),
            error_handler: self.error_handler.clone(),
        }
    }
}

