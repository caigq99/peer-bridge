use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::Mutex;
use log::{info, warn, error, debug};
use serde::{Serialize, Deserialize};

// 错误类型定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TransferError {
    // 网络相关错误
    NetworkConnectionLost,
    NetworkTimeout,
    NetworkUnreachable,
    BandwidthLimitExceeded,
    
    // 文件相关错误
    FileNotFound(String),
    FilePermissionDenied(String),
    FileCorrupted(String),
    InsufficientDiskSpace,
    
    // 协议相关错误
    ProtocolError(String),
    InvalidMessage(String),
    UnsupportedVersion,
    HandshakeFailure,
    
    // 加密相关错误
    EncryptionFailure(String),
    DecryptionFailure(String),
    KeyExchangeFailure(String),
    SecurityViolation(String),
    
    // 传输相关错误
    ChunkMismatch(u32),
    IntegrityCheckFailure(String),
    TransferCancelled,
    SessionExpired,
    
    // 系统相关错误
    OutOfMemory,
    ResourceExhausted,
    SystemError(String),
    UnknownError(String),
}

// 错误统计信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorStats {
    pub total_errors: u64,
    pub network_errors: u64,
    pub file_errors: u64,
    pub protocol_errors: u64,
    pub encryption_errors: u64,
    pub transfer_errors: u64,
    pub system_errors: u64,
    pub last_error_time: u64,
    pub error_rate: f64, // 错误/总请求
}

// 重试策略
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetryPolicy {
    pub max_retries: u32,
    pub base_delay: Duration,
    pub max_delay: Duration,
    pub backoff_multiplier: f64,
    pub jitter_enabled: bool,
}

// 连接恢复策略
#[derive(Debug, Clone)]
pub struct ConnectionRecovery {
    retry_attempts: Arc<Mutex<HashMap<String, u32>>>,
    last_attempt_time: Arc<Mutex<HashMap<String, Instant>>>,
    policy: RetryPolicy,
}

// 传输中断处理器
#[derive(Debug, Clone)]
pub struct TransferInterruptHandler {
    interrupted_sessions: Arc<Mutex<HashMap<String, InterruptedSession>>>,
    recovery_queue: Arc<Mutex<Vec<String>>>,
    auto_resume_enabled: Arc<Mutex<bool>>,
}

// 中断的传输会话信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterruptedSession {
    pub session_id: String,
    pub device_id: String,
    pub file_path: String,
    pub last_chunk: u32,
    pub total_chunks: u32,
    pub interrupt_reason: TransferError,
    pub interrupt_time: u64,
    pub retry_count: u32,
    pub recoverable: bool,
}

// 网络异常检测器
#[derive(Debug)]
pub struct NetworkAnomalyDetector {
    latency_samples: Arc<Mutex<Vec<f64>>>,
    bandwidth_samples: Arc<Mutex<Vec<f64>>>,
    packet_loss_samples: Arc<Mutex<Vec<f64>>>,
    baseline_metrics: Arc<Mutex<NetworkBaseline>>,
    anomaly_threshold: f64,
}

// 网络基线指标
#[derive(Debug, Clone)]
struct NetworkBaseline {
    avg_latency: f64,
    avg_bandwidth: f64,
    avg_packet_loss: f64,
    std_deviation_latency: f64,
    std_deviation_bandwidth: f64,
    last_update: Instant,
}

// 错误处理管理器
pub struct ErrorHandlingManager {
    error_stats: Arc<Mutex<ErrorStats>>,
    connection_recovery: ConnectionRecovery,
    interrupt_handler: TransferInterruptHandler,
    anomaly_detector: NetworkAnomalyDetector,
    error_history: Arc<Mutex<Vec<ErrorRecord>>>,
}

// 错误记录
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorRecord {
    pub timestamp: u64,
    pub session_id: Option<String>,
    pub error: TransferError,
    pub context: String,
    pub resolved: bool,
    pub resolution_time: Option<u64>,
}

// 错误处理结果
#[derive(Debug, Clone)]
pub enum ErrorHandlingResult {
    Resolved,
    Retry(Duration),
    Abort(String),
    RequiresUserIntervention(String),
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_retries: 3,
            base_delay: Duration::from_secs(1),
            max_delay: Duration::from_secs(60),
            backoff_multiplier: 2.0,
            jitter_enabled: true,
        }
    }
}

impl ConnectionRecovery {
    pub fn new(policy: Option<RetryPolicy>) -> Self {
        Self {
            retry_attempts: Arc::new(Mutex::new(HashMap::new())),
            last_attempt_time: Arc::new(Mutex::new(HashMap::new())),
            policy: policy.unwrap_or_default(),
        }
    }
    
    // 检查是否可以重试连接
    pub async fn can_retry(&self, device_id: &str) -> bool {
        let attempts = self.retry_attempts.lock().await;
        let attempt_count = attempts.get(device_id).copied().unwrap_or(0);
        attempt_count < self.policy.max_retries
    }
    
    // 记录重试尝试
    pub async fn record_retry_attempt(&self, device_id: &str) {
        let mut attempts = self.retry_attempts.lock().await;
        let mut last_times = self.last_attempt_time.lock().await;
        
        let count = attempts.entry(device_id.to_string()).or_insert(0);
        *count += 1;
        last_times.insert(device_id.to_string(), Instant::now());
        
        debug!("记录设备 {} 的重试尝试，当前次数: {}", device_id, count);
    }
    
    // 计算下次重试延迟
    pub async fn calculate_retry_delay(&self, device_id: &str) -> Duration {
        let attempts = self.retry_attempts.lock().await;
        let attempt_count = attempts.get(device_id).copied().unwrap_or(0);
        
        let delay = self.policy.base_delay.as_secs_f64() 
                   * self.policy.backoff_multiplier.powi(attempt_count as i32);
        
        let mut final_delay = Duration::from_secs_f64(delay.min(self.policy.max_delay.as_secs_f64()));
        
        // 添加抖动以避免雷群效应
        if self.policy.jitter_enabled {
            use std::collections::hash_map::DefaultHasher;
            use std::hash::{Hash, Hasher};
            
            // 使用简单的伪随机数生成器
            let mut hasher = DefaultHasher::new();
            device_id.hash(&mut hasher);
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos().hash(&mut hasher);
            let hash = hasher.finish();
            let jitter = (hash % 1000) as f64 / 10000.0 * final_delay.as_secs_f64();
            final_delay = Duration::from_secs_f64(final_delay.as_secs_f64() + jitter);
        }
        
        debug!("设备 {} 下次重试延迟: {:?}", device_id, final_delay);
        final_delay
    }
    
    // 重置重试计数
    pub async fn reset_retry_count(&self, device_id: &str) {
        let mut attempts = self.retry_attempts.lock().await;
        let mut last_times = self.last_attempt_time.lock().await;
        
        attempts.remove(device_id);
        last_times.remove(device_id);
        
        debug!("重置设备 {} 的重试计数", device_id);
    }
    
    // 清理过期的重试记录
    pub async fn cleanup_expired_retries(&self) {
        let mut attempts = self.retry_attempts.lock().await;
        let mut last_times = self.last_attempt_time.lock().await;
        
        let now = Instant::now();
        let expired_threshold = Duration::from_secs(3600); // 1小时过期
        
        let mut expired_devices = Vec::new();
        for (device_id, &last_time) in last_times.iter() {
            if now.duration_since(last_time) > expired_threshold {
                expired_devices.push(device_id.clone());
            }
        }
        
        for device_id in expired_devices {
            attempts.remove(&device_id);
            last_times.remove(&device_id);
            debug!("清理过期的重试记录: {}", device_id);
        }
    }
}

impl TransferInterruptHandler {
    pub fn new() -> Self {
        Self {
            interrupted_sessions: Arc::new(Mutex::new(HashMap::new())),
            recovery_queue: Arc::new(Mutex::new(Vec::new())),
            auto_resume_enabled: Arc::new(Mutex::new(true)),
        }
    }
    
    // 记录传输中断
    pub async fn record_interrupt(
        &self,
        session_id: String,
        device_id: String,
        file_path: String,
        last_chunk: u32,
        total_chunks: u32,
        reason: TransferError,
    ) {
        let recoverable = self.is_recoverable_error(&reason);
        
        let interrupted_session = InterruptedSession {
            session_id: session_id.clone(),
            device_id,
            file_path,
            last_chunk,
            total_chunks,
            interrupt_reason: reason,
            interrupt_time: SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs(),
            retry_count: 0,
            recoverable,
        };
        
        let mut sessions = self.interrupted_sessions.lock().await;
        sessions.insert(session_id.clone(), interrupted_session);
        
        // 如果错误是可恢复的，添加到恢复队列
        if recoverable {
            let mut queue = self.recovery_queue.lock().await;
            if !queue.contains(&session_id) {
                queue.push(session_id.clone());
                info!("传输会话 {} 已添加到恢复队列", session_id);
            }
        }
        
        warn!("记录传输中断: {} at chunk {}/{}", session_id, last_chunk, total_chunks);
    }
    
    // 获取下一个待恢复的会话
    pub async fn get_next_recovery_session(&self) -> Option<InterruptedSession> {
        let mut queue = self.recovery_queue.lock().await;
        let sessions = self.interrupted_sessions.lock().await;
        
        while let Some(session_id) = queue.pop() {
            if let Some(session) = sessions.get(&session_id) {
                return Some(session.clone());
            }
        }
        
        None
    }
    
    // 标记会话为已恢复
    pub async fn mark_session_recovered(&self, session_id: &str) {
        let mut sessions = self.interrupted_sessions.lock().await;
        sessions.remove(session_id);
        
        info!("传输会话 {} 已成功恢复", session_id);
    }
    
    // 增加重试计数
    pub async fn increment_retry_count(&self, session_id: &str) {
        let mut sessions = self.interrupted_sessions.lock().await;
        if let Some(session) = sessions.get_mut(session_id) {
            session.retry_count += 1;
            
            // 如果重试次数过多，标记为不可恢复
            if session.retry_count >= 5 {
                session.recoverable = false;
                warn!("传输会话 {} 重试次数过多，标记为不可恢复", session_id);
            }
        }
    }
    
    // 判断错误是否可恢复
    fn is_recoverable_error(&self, error: &TransferError) -> bool {
        match error {
            TransferError::NetworkConnectionLost |
            TransferError::NetworkTimeout |
            TransferError::NetworkUnreachable |
            TransferError::ChunkMismatch(_) |
            TransferError::BandwidthLimitExceeded => true,
            
            TransferError::FileCorrupted(_) |
            TransferError::IntegrityCheckFailure(_) |
            TransferError::TransferCancelled |
            TransferError::SecurityViolation(_) |
            TransferError::UnsupportedVersion => false,
            
            _ => false,
        }
    }
    
    // 设置自动恢复状态
    pub async fn set_auto_resume(&self, enabled: bool) {
        let mut auto_resume = self.auto_resume_enabled.lock().await;
        *auto_resume = enabled;
        info!("自动恢复已{}", if enabled { "启用" } else { "禁用" });
    }
    
    // 检查是否启用自动恢复
    pub async fn is_auto_resume_enabled(&self) -> bool {
        *self.auto_resume_enabled.lock().await
    }
    
    // 获取中断会话统计
    pub async fn get_interrupt_stats(&self) -> (usize, usize, usize) {
        let sessions = self.interrupted_sessions.lock().await;
        let queue = self.recovery_queue.lock().await;
        
        let total_interrupted = sessions.len();
        let recoverable_count = sessions.values().filter(|s| s.recoverable).count();
        let queued_count = queue.len();
        
        (total_interrupted, recoverable_count, queued_count)
    }
}

impl NetworkAnomalyDetector {
    pub fn new(anomaly_threshold: f64) -> Self {
        Self {
            latency_samples: Arc::new(Mutex::new(Vec::with_capacity(100))),
            bandwidth_samples: Arc::new(Mutex::new(Vec::with_capacity(100))),
            packet_loss_samples: Arc::new(Mutex::new(Vec::with_capacity(100))),
            baseline_metrics: Arc::new(Mutex::new(NetworkBaseline {
                avg_latency: 0.0,
                avg_bandwidth: 0.0,
                avg_packet_loss: 0.0,
                std_deviation_latency: 0.0,
                std_deviation_bandwidth: 0.0,
                last_update: Instant::now(),
            })),
            anomaly_threshold,
        }
    }
    
    // 添加网络指标样本
    pub async fn add_network_sample(&self, latency: f64, bandwidth: f64, packet_loss: f64) {
        // 添加样本到各个队列
        {
            let mut latency_samples = self.latency_samples.lock().await;
            latency_samples.push(latency);
            if latency_samples.len() > 100 {
                latency_samples.remove(0);
            }
        }
        
        {
            let mut bandwidth_samples = self.bandwidth_samples.lock().await;
            bandwidth_samples.push(bandwidth);
            if bandwidth_samples.len() > 100 {
                bandwidth_samples.remove(0);
            }
        }
        
        {
            let mut packet_loss_samples = self.packet_loss_samples.lock().await;
            packet_loss_samples.push(packet_loss);
            if packet_loss_samples.len() > 100 {
                packet_loss_samples.remove(0);
            }
        }
        
        // 定期更新基线指标
        let mut baseline = self.baseline_metrics.lock().await;
        if baseline.last_update.elapsed() > Duration::from_secs(60) {
            self.update_baseline_metrics(&mut baseline).await;
        }
    }
    
    // 检测网络异常
    pub async fn detect_anomaly(&self) -> Option<String> {
        let baseline = self.baseline_metrics.lock().await;
        
        let latency_samples = self.latency_samples.lock().await;
        let bandwidth_samples = self.bandwidth_samples.lock().await;
        let packet_loss_samples = self.packet_loss_samples.lock().await;
        
        if latency_samples.len() < 10 {
            return None; // 样本数不足，无法检测
        }
        
        // 计算最近的平均值
        let recent_latency: f64 = latency_samples.iter().rev().take(5).sum::<f64>() / 5.0;
        let recent_bandwidth: f64 = bandwidth_samples.iter().rev().take(5).sum::<f64>() / 5.0;
        let recent_packet_loss: f64 = packet_loss_samples.iter().rev().take(5).sum::<f64>() / 5.0;
        
        // 检测延迟异常
        if (recent_latency - baseline.avg_latency).abs() > baseline.std_deviation_latency * self.anomaly_threshold {
            return Some(format!("延迟异常: 当前 {:.2}ms, 基线 {:.2}ms", recent_latency, baseline.avg_latency));
        }
        
        // 检测带宽异常
        if baseline.avg_bandwidth > 0.0 {
            let bandwidth_deviation = (recent_bandwidth - baseline.avg_bandwidth).abs() / baseline.avg_bandwidth;
            if bandwidth_deviation > self.anomaly_threshold {
                return Some(format!("带宽异常: 当前 {:.2} MB/s, 基线 {:.2} MB/s", 
                                  recent_bandwidth / 1024.0 / 1024.0, 
                                  baseline.avg_bandwidth / 1024.0 / 1024.0));
            }
        }
        
        // 检测丢包率异常
        if recent_packet_loss > baseline.avg_packet_loss + 0.05 {
            return Some(format!("丢包率异常: 当前 {:.1}%, 基线 {:.1}%", 
                              recent_packet_loss * 100.0, 
                              baseline.avg_packet_loss * 100.0));
        }
        
        None
    }
    
    // 更新基线指标
    async fn update_baseline_metrics(&self, baseline: &mut NetworkBaseline) {
        let latency_samples = self.latency_samples.lock().await;
        let bandwidth_samples = self.bandwidth_samples.lock().await;
        let packet_loss_samples = self.packet_loss_samples.lock().await;
        
        if !latency_samples.is_empty() {
            baseline.avg_latency = latency_samples.iter().sum::<f64>() / latency_samples.len() as f64;
            baseline.std_deviation_latency = self.calculate_std_deviation(&latency_samples, baseline.avg_latency);
        }
        
        if !bandwidth_samples.is_empty() {
            baseline.avg_bandwidth = bandwidth_samples.iter().sum::<f64>() / bandwidth_samples.len() as f64;
            baseline.std_deviation_bandwidth = self.calculate_std_deviation(&bandwidth_samples, baseline.avg_bandwidth);
        }
        
        if !packet_loss_samples.is_empty() {
            baseline.avg_packet_loss = packet_loss_samples.iter().sum::<f64>() / packet_loss_samples.len() as f64;
        }
        
        baseline.last_update = Instant::now();
        
        debug!("更新网络基线指标 - 延迟: {:.2}ms (±{:.2}), 带宽: {:.2} MB/s, 丢包率: {:.1}%",
               baseline.avg_latency, baseline.std_deviation_latency,
               baseline.avg_bandwidth / 1024.0 / 1024.0,
               baseline.avg_packet_loss * 100.0);
    }
    
    // 计算标准差
    fn calculate_std_deviation(&self, samples: &[f64], mean: f64) -> f64 {
        if samples.len() <= 1 {
            return 0.0;
        }
        
        let variance = samples.iter()
            .map(|&x| (x - mean).powi(2))
            .sum::<f64>() / (samples.len() - 1) as f64;
        
        variance.sqrt()
    }
}

impl ErrorHandlingManager {
    pub fn new() -> Self {
        Self {
            error_stats: Arc::new(Mutex::new(ErrorStats {
                total_errors: 0,
                network_errors: 0,
                file_errors: 0,
                protocol_errors: 0,
                encryption_errors: 0,
                transfer_errors: 0,
                system_errors: 0,
                last_error_time: 0,
                error_rate: 0.0,
            })),
            connection_recovery: ConnectionRecovery::new(None),
            interrupt_handler: TransferInterruptHandler::new(),
            anomaly_detector: NetworkAnomalyDetector::new(2.0), // 2个标准差作为异常阈值
            error_history: Arc::new(Mutex::new(Vec::new())),
        }
    }
    
    // 处理错误
    pub async fn handle_error(
        &self,
        error: TransferError,
        session_id: Option<String>,
        context: String,
    ) -> ErrorHandlingResult {
        // 记录错误
        self.record_error(error.clone(), session_id.clone(), context.clone()).await;
        
        match error {
            // 网络连接错误 - 尝试重连
            TransferError::NetworkConnectionLost | 
            TransferError::NetworkTimeout | 
            TransferError::NetworkUnreachable => {
                if let Some(ref id) = session_id {
                    if self.connection_recovery.can_retry(id).await {
                        self.connection_recovery.record_retry_attempt(id).await;
                        let delay = self.connection_recovery.calculate_retry_delay(id).await;
                        info!("网络错误，将在 {:?} 后重试连接", delay);
                        return ErrorHandlingResult::Retry(delay);
                    } else {
                        warn!("网络连接重试次数已用尽");
                        return ErrorHandlingResult::Abort("网络连接重试次数已用尽".to_string());
                    }
                }
                ErrorHandlingResult::RequiresUserIntervention("网络连接失败，请检查网络状态".to_string())
            }
            
            // 文件相关错误
            TransferError::FileNotFound(path) => {
                ErrorHandlingResult::Abort(format!("文件未找到: {}", path))
            }
            
            TransferError::FilePermissionDenied(path) => {
                ErrorHandlingResult::RequiresUserIntervention(
                    format!("文件权限不足: {}，请检查文件权限", path)
                )
            }
            
            TransferError::InsufficientDiskSpace => {
                ErrorHandlingResult::RequiresUserIntervention(
                    "磁盘空间不足，请清理空间后重试".to_string()
                )
            }
            
            // 协议错误
            TransferError::UnsupportedVersion => {
                ErrorHandlingResult::Abort("协议版本不兼容".to_string())
            }
            
            TransferError::HandshakeFailure => {
                ErrorHandlingResult::Retry(Duration::from_secs(5))
            }
            
            // 传输相关错误
            TransferError::ChunkMismatch(_) | 
            TransferError::IntegrityCheckFailure(_) => {
                ErrorHandlingResult::Retry(Duration::from_secs(2))
            }
            
            TransferError::TransferCancelled => {
                ErrorHandlingResult::Abort("传输已被用户取消".to_string())
            }
            
            // 系统错误
            TransferError::OutOfMemory | 
            TransferError::ResourceExhausted => {
                ErrorHandlingResult::RequiresUserIntervention(
                    "系统资源不足，请关闭其他程序后重试".to_string()
                )
            }
            
            _ => {
                ErrorHandlingResult::Abort("未知错误".to_string())
            }
        }
    }
    
    // 记录错误
    async fn record_error(&self, error: TransferError, session_id: Option<String>, context: String) {
        let timestamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
        
        // 更新错误统计
        {
            let mut stats = self.error_stats.lock().await;
            stats.total_errors += 1;
            stats.last_error_time = timestamp;
            
            match error {
                TransferError::NetworkConnectionLost |
                TransferError::NetworkTimeout |
                TransferError::NetworkUnreachable |
                TransferError::BandwidthLimitExceeded => stats.network_errors += 1,
                
                TransferError::FileNotFound(_) |
                TransferError::FilePermissionDenied(_) |
                TransferError::FileCorrupted(_) |
                TransferError::InsufficientDiskSpace => stats.file_errors += 1,
                
                TransferError::ProtocolError(_) |
                TransferError::InvalidMessage(_) |
                TransferError::UnsupportedVersion |
                TransferError::HandshakeFailure => stats.protocol_errors += 1,
                
                TransferError::EncryptionFailure(_) |
                TransferError::DecryptionFailure(_) |
                TransferError::KeyExchangeFailure(_) |
                TransferError::SecurityViolation(_) => stats.encryption_errors += 1,
                
                TransferError::ChunkMismatch(_) |
                TransferError::IntegrityCheckFailure(_) |
                TransferError::TransferCancelled |
                TransferError::SessionExpired => stats.transfer_errors += 1,
                
                TransferError::OutOfMemory |
                TransferError::ResourceExhausted |
                TransferError::SystemError(_) |
                TransferError::UnknownError(_) => stats.system_errors += 1,
            }
        }
        
        // 添加到错误历史
        let error_record = ErrorRecord {
            timestamp,
            session_id: session_id.clone(),
            error: error.clone(),
            context,
            resolved: false,
            resolution_time: None,
        };
        
        {
            let mut history = self.error_history.lock().await;
            history.push(error_record);
            
            // 保持历史记录在合理范围内
            if history.len() > 1000 {
                history.remove(0);
            }
        }
        
        error!("记录错误: {:?} (会话: {:?})", error, session_id);
    }
    
    // 获取连接恢复管理器
    pub fn connection_recovery(&self) -> &ConnectionRecovery {
        &self.connection_recovery
    }
    
    // 获取传输中断处理器
    pub fn interrupt_handler(&self) -> &TransferInterruptHandler {
        &self.interrupt_handler
    }
    
    // 获取网络异常检测器
    pub fn anomaly_detector(&self) -> &NetworkAnomalyDetector {
        &self.anomaly_detector
    }
    
    // 获取错误统计
    pub async fn get_error_stats(&self) -> ErrorStats {
        self.error_stats.lock().await.clone()
    }
    
    // 获取错误历史
    pub async fn get_error_history(&self, limit: Option<usize>) -> Vec<ErrorRecord> {
        let history = self.error_history.lock().await;
        let limit = limit.unwrap_or(history.len());
        history.iter().rev().take(limit).cloned().collect()
    }
    
    // 标记错误为已解决
    pub async fn mark_error_resolved(&self, timestamp: u64) {
        let mut history = self.error_history.lock().await;
        if let Some(record) = history.iter_mut().find(|r| r.timestamp == timestamp) {
            record.resolved = true;
            record.resolution_time = Some(
                SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
            );
        }
    }
    
    // 执行定期维护
    pub async fn periodic_maintenance(&self) {
        // 清理过期的重试记录
        self.connection_recovery.cleanup_expired_retries().await;
        
        // 计算错误率
        {
            let mut stats = self.error_stats.lock().await;
            let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
            let time_window = 3600; // 1小时窗口
            
            if now - stats.last_error_time < time_window {
                let history = self.error_history.lock().await;
                let recent_errors = history.iter()
                    .filter(|r| now - r.timestamp < time_window)
                    .count() as f64;
                
                // 假设在时间窗口内有一定数量的总请求（简化计算）
                let estimated_total_requests = 1000.0;
                stats.error_rate = recent_errors / estimated_total_requests;
            } else {
                stats.error_rate = 0.0;
            }
        }
        
        info!("错误处理维护已完成");
    }
}

impl Default for TransferInterruptHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl Default for ErrorHandlingManager {
    fn default() -> Self {
        Self::new()
    }
}
