use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::{Mutex, Semaphore};
use tokio::io::AsyncReadExt;
use log::{info, debug};
use anyhow::Result;
use serde::{Serialize, Deserialize};

// 性能配置常量
const DEFAULT_CHUNK_SIZE: usize = 64 * 1024; // 64KB 默认块大小
const ADAPTIVE_CHUNK_MIN: usize = 16 * 1024; // 16KB 最小块大小
const ADAPTIVE_CHUNK_MAX: usize = 1024 * 1024; // 1MB 最大块大小
const MAX_CONCURRENT_CHUNKS: usize = 8; // 最大并发块数
const BANDWIDTH_SAMPLE_WINDOW: usize = 10; // 带宽采样窗口
const RESUME_CHUNK_SIZE: usize = 256 * 1024; // 256KB 断点续传块大小
const CONNECTION_TIMEOUT: u64 = 30; // 连接超时时间（秒）
const TRANSFER_TIMEOUT: u64 = 300; // 传输超时时间（秒）

// 网络性能统计
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkStats {
    pub bytes_sent: u64,
    pub bytes_received: u64,
    pub packets_sent: u64,
    pub packets_received: u64,
    pub packets_lost: u64,
    pub average_latency: f64, // 毫秒
    pub current_bandwidth: f64, // 字节/秒
    pub peak_bandwidth: f64,
    pub connection_time: Duration,
    pub error_count: u64,
}

// 带宽管理器
#[derive(Debug, Clone)]
pub struct BandwidthManager {
    max_bandwidth: Arc<Mutex<u64>>, // 字节/秒
    current_usage: Arc<Mutex<u64>>,
    sample_window: Arc<Mutex<Vec<(Instant, u64)>>>,
    last_reset: Arc<Mutex<Instant>>,
}

// 自适应块大小管理器
#[derive(Debug, Clone)]
pub struct AdaptiveChunkManager {
    current_chunk_size: Arc<Mutex<usize>>,
    performance_history: Arc<Mutex<Vec<PerformanceSample>>>,
    last_adjustment: Arc<Mutex<Instant>>,
}

// 性能采样数据
#[derive(Debug, Clone)]
struct PerformanceSample {
    timestamp: Instant,
    chunk_size: usize,
    transfer_speed: f64, // 字节/秒
    latency: f64, // 毫秒
    error_rate: f64, // 错误率
}

// 断点续传管理器
#[derive(Debug, Clone)]
pub struct ResumeManager {
    session_states: Arc<Mutex<HashMap<String, TransferState>>>,
}

// 传输状态（用于断点续传）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferState {
    pub session_id: String,
    pub file_path: String,
    pub total_size: u64,
    pub transferred_chunks: Vec<bool>, // 记录已传输的块
    pub chunk_size: usize,
    pub file_hash: String,
    pub created_at: u64,
    pub last_update: u64,
}

// 并发传输管理器
#[derive(Debug)]
pub struct ConcurrentTransferManager {
    semaphore: Arc<Semaphore>,
    active_transfers: Arc<Mutex<HashMap<String, TransferHandle>>>,
    max_concurrent: usize,
}

// 传输句柄
#[derive(Debug)]
struct TransferHandle {
    session_id: String,
    start_time: Instant,
    bytes_transferred: Arc<Mutex<u64>>,
    cancel_token: Arc<Mutex<bool>>,
}

// 性能优化管理器
pub struct PerformanceManager {
    bandwidth_manager: BandwidthManager,
    adaptive_chunk_manager: AdaptiveChunkManager,
    resume_manager: ResumeManager,
    concurrent_manager: ConcurrentTransferManager,
    stats: Arc<Mutex<NetworkStats>>,
}

impl BandwidthManager {
    pub fn new(max_bandwidth: u64) -> Self {
        Self {
            max_bandwidth: Arc::new(Mutex::new(max_bandwidth)),
            current_usage: Arc::new(Mutex::new(0)),
            sample_window: Arc::new(Mutex::new(Vec::with_capacity(BANDWIDTH_SAMPLE_WINDOW))),
            last_reset: Arc::new(Mutex::new(Instant::now())),
        }
    }
    
    // 检查是否可以发送数据
    pub async fn can_send(&self, bytes: u64) -> bool {
        let mut current_usage = self.current_usage.lock().await;
        let mut last_reset = self.last_reset.lock().await;
        let max_bandwidth = *self.max_bandwidth.lock().await;
        let now = Instant::now();
        
        // 每秒重置使用量
        if now.duration_since(*last_reset) >= Duration::from_secs(1) {
            *current_usage = 0;
            *last_reset = now;
        }
        
        *current_usage + bytes <= max_bandwidth
    }
    
    // 记录已发送的数据量
    pub async fn record_sent(&self, bytes: u64) {
        let mut current_usage = self.current_usage.lock().await;
        *current_usage += bytes;
        
        // 更新采样窗口
        let mut samples = self.sample_window.lock().await;
        samples.push((Instant::now(), bytes));
        
        // 保持窗口大小
        if samples.len() > BANDWIDTH_SAMPLE_WINDOW {
            samples.remove(0);
        }
    }
    
    // 计算当前带宽使用率
    pub async fn get_current_bandwidth(&self) -> f64 {
        let samples = self.sample_window.lock().await;
        if samples.len() < 2 {
            return 0.0;
        }
        
        let total_bytes: u64 = samples.iter().map(|(_, bytes)| *bytes).sum();
        let time_span = samples.last().unwrap().0.duration_since(samples.first().unwrap().0);
        
        if time_span.as_secs_f64() > 0.0 {
            total_bytes as f64 / time_span.as_secs_f64()
        } else {
            0.0
        }
    }
    
    // 动态调整带宽限制
    pub async fn adjust_bandwidth(&self, utilization_ratio: f64) {
        let mut max_bandwidth = self.max_bandwidth.lock().await;
        if utilization_ratio > 0.9 {
            // 网络拥塞，降低带宽限制
            *max_bandwidth = (*max_bandwidth as f64 * 0.8) as u64;
        } else if utilization_ratio < 0.5 {
            // 网络空闲，可以提高带宽限制
            *max_bandwidth = (*max_bandwidth as f64 * 1.2) as u64;
        }
        
        debug!("调整带宽限制到: {} 字节/秒", *max_bandwidth);
    }
}

impl AdaptiveChunkManager {
    pub fn new() -> Self {
        Self {
            current_chunk_size: Arc::new(Mutex::new(DEFAULT_CHUNK_SIZE)),
            performance_history: Arc::new(Mutex::new(Vec::new())),
            last_adjustment: Arc::new(Mutex::new(Instant::now())),
        }
    }
    
    // 获取当前最优块大小
    pub async fn get_optimal_chunk_size(&self) -> usize {
        *self.current_chunk_size.lock().await
    }
    
    // 记录性能样本
    pub async fn record_performance(
        &self,
        chunk_size: usize,
        transfer_speed: f64,
        latency: f64,
        error_rate: f64,
    ) {
        let sample = PerformanceSample {
            timestamp: Instant::now(),
            chunk_size,
            transfer_speed,
            latency,
            error_rate,
        };
        
        let mut history = self.performance_history.lock().await;
        history.push(sample);
        
        // 保持历史记录在合理范围内
        if history.len() > 100 {
            history.remove(0);
        }
        
        // 检查是否需要调整块大小
        let last_adjustment = *self.last_adjustment.lock().await;
        if Instant::now().duration_since(last_adjustment) > Duration::from_secs(10) {
            self.adjust_chunk_size().await;
        }
    }
    
    // 自动调整块大小
    async fn adjust_chunk_size(&self) {
        let history = self.performance_history.lock().await;
        if history.len() < 5 {
            return;
        }
        
        // 分析最近的性能数据
        let recent_samples: Vec<_> = history.iter().rev().take(10).collect();
        let avg_speed: f64 = recent_samples.iter().map(|s| s.transfer_speed).sum::<f64>() / recent_samples.len() as f64;
        let avg_latency: f64 = recent_samples.iter().map(|s| s.latency).sum::<f64>() / recent_samples.len() as f64;
        let avg_error_rate: f64 = recent_samples.iter().map(|s| s.error_rate).sum::<f64>() / recent_samples.len() as f64;
        
        let mut current_size = self.current_chunk_size.lock().await;
        let mut last_adjustment = self.last_adjustment.lock().await;
        
        // 基于性能指标调整块大小
        if avg_error_rate > 0.1 || avg_latency > 1000.0 {
            // 错误率高或延迟大，减小块大小
            *current_size = (*current_size / 2).max(ADAPTIVE_CHUNK_MIN);
            info!("由于高错误率/延迟，减小块大小到: {} 字节", *current_size);
        } else if avg_speed > 1024.0 * 1024.0 && avg_error_rate < 0.01 {
            // 传输速度快且错误率低，可以增大块大小
            *current_size = (*current_size * 2).min(ADAPTIVE_CHUNK_MAX);
            info!("优化传输性能，增大块大小到: {} 字节", *current_size);
        }
        
        *last_adjustment = Instant::now();
        drop(history);
    }
}

impl ResumeManager {
    pub fn new() -> Self {
        Self {
            session_states: Arc::new(Mutex::new(HashMap::new())),
        }
    }
    
    // 创建传输状态
    pub async fn create_transfer_state(
        &self,
        session_id: String,
        file_path: String,
        total_size: u64,
        chunk_size: usize,
        file_hash: String,
    ) -> Result<()> {
        let total_chunks = total_size.div_ceil(chunk_size as u64);
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
        
        let state = TransferState {
            session_id: session_id.clone(),
            file_path,
            total_size,
            transferred_chunks: vec![false; total_chunks as usize],
            chunk_size,
            file_hash,
            created_at: now,
            last_update: now,
        };
        
        let mut states = self.session_states.lock().await;
        states.insert(session_id.clone(), state);
        
        info!("创建断点续传状态: {} (总块数: {})", session_id, total_chunks);
        Ok(())
    }
    
    // 标记块为已传输
    pub async fn mark_chunk_transferred(&self, session_id: &str, chunk_id: u32) -> Result<()> {
        let mut states = self.session_states.lock().await;
        if let Some(state) = states.get_mut(session_id) {
            if (chunk_id as usize) < state.transferred_chunks.len() {
                state.transferred_chunks[chunk_id as usize] = true;
                state.last_update = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
                debug!("标记块 {} 为已传输 (会话: {})", chunk_id, session_id);
            }
        }
        Ok(())
    }
    
    // 获取下一个未传输的块ID
    pub async fn get_next_chunk(&self, session_id: &str) -> Option<u32> {
        let states = self.session_states.lock().await;
        if let Some(state) = states.get(session_id) {
            for (i, &transferred) in state.transferred_chunks.iter().enumerate() {
                if !transferred {
                    return Some(i as u32);
                }
            }
        }
        None
    }
    
    // 计算传输进度
    pub async fn get_transfer_progress(&self, session_id: &str) -> f64 {
        let states = self.session_states.lock().await;
        if let Some(state) = states.get(session_id) {
            let completed = state.transferred_chunks.iter().filter(|&&x| x).count();
            completed as f64 / state.transferred_chunks.len() as f64
        } else {
            0.0
        }
    }
    
    // 检查是否可以恢复传输
    pub async fn can_resume(&self, session_id: &str, file_hash: &str) -> bool {
        let states = self.session_states.lock().await;
        if let Some(state) = states.get(session_id) {
            state.file_hash == file_hash
        } else {
            false
        }
    }
    
    // 清理过期的传输状态
    pub async fn cleanup_expired_states(&self, max_age_hours: u64) {
        let mut states = self.session_states.lock().await;
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
        let max_age_secs = max_age_hours * 3600;
        
        let mut expired_sessions = Vec::new();
        for (session_id, state) in states.iter() {
            if now - state.last_update > max_age_secs {
                expired_sessions.push(session_id.clone());
            }
        }
        
        for session_id in expired_sessions {
            states.remove(&session_id);
            info!("清理过期的断点续传状态: {}", session_id);
        }
    }
    
    // 保存传输状态到文件
    pub async fn save_state_to_file(&self, session_id: &str, file_path: &str) -> Result<()> {
        let states = self.session_states.lock().await;
        if let Some(state) = states.get(session_id) {
            let json_data = serde_json::to_string_pretty(state)?;
            tokio::fs::write(file_path, json_data).await?;
            debug!("保存断点续传状态到文件: {}", file_path);
        }
        Ok(())
    }
    
    // 从文件加载传输状态
    pub async fn load_state_from_file(&self, file_path: &str) -> Result<String> {
        let json_data = tokio::fs::read_to_string(file_path).await?;
        let state: TransferState = serde_json::from_str(&json_data)?;
        let session_id = state.session_id.clone();
        
        let mut states = self.session_states.lock().await;
        states.insert(session_id.clone(), state);
        
        info!("从文件加载断点续传状态: {}", session_id);
        Ok(session_id)
    }
}

impl ConcurrentTransferManager {
    pub fn new(max_concurrent: usize) -> Self {
        Self {
            semaphore: Arc::new(Semaphore::new(max_concurrent)),
            active_transfers: Arc::new(Mutex::new(HashMap::new())),
            max_concurrent,
        }
    }
    
    // 申请传输槽位
    pub async fn acquire_transfer_slot(&self, session_id: String) -> Result<()> {
        let permit = self.semaphore.clone().acquire_owned().await?;
        
        let handle = TransferHandle {
            session_id: session_id.clone(),
            start_time: Instant::now(),
            bytes_transferred: Arc::new(Mutex::new(0)),
            cancel_token: Arc::new(Mutex::new(false)),
        };
        
        let mut active = self.active_transfers.lock().await;
        active.insert(session_id.clone(), handle);
        
        // 持有permit直到传输完成
        tokio::spawn(async move {
            // permit会在这个作用域结束时自动释放
            drop(permit);
        });
        
        info!("获得传输槽位: {} (当前活跃: {}/{})", session_id, active.len(), self.max_concurrent);
        Ok(())
    }
    
    // 释放传输槽位
    pub async fn release_transfer_slot(&self, session_id: &str) {
        let mut active = self.active_transfers.lock().await;
        if let Some(handle) = active.remove(session_id) {
            let duration = handle.start_time.elapsed();
            info!("释放传输槽位: {} (耗时: {:?})", session_id, duration);
        }
    }
    
    // 更新传输进度
    pub async fn update_transfer_progress(&self, session_id: &str, bytes: u64) {
        let active = self.active_transfers.lock().await;
        if let Some(handle) = active.get(session_id) {
            let mut transferred = handle.bytes_transferred.lock().await;
            *transferred += bytes;
        }
    }
    
    // 取消传输
    pub async fn cancel_transfer(&self, session_id: &str) -> Result<()> {
        let active = self.active_transfers.lock().await;
        if let Some(handle) = active.get(session_id) {
            let mut cancel_token = handle.cancel_token.lock().await;
            *cancel_token = true;
            info!("取消传输: {}", session_id);
        }
        Ok(())
    }
    
    // 检查传输是否被取消
    pub async fn is_transfer_cancelled(&self, session_id: &str) -> bool {
        let active = self.active_transfers.lock().await;
        if let Some(handle) = active.get(session_id) {
            let cancel_token = handle.cancel_token.lock().await;
            *cancel_token
        } else {
            false
        }
    }
    
    // 获取活跃传输统计
    pub async fn get_active_transfers_stats(&self) -> HashMap<String, (Duration, u64)> {
        let active = self.active_transfers.lock().await;
        let mut stats = HashMap::new();
        
        for (session_id, handle) in active.iter() {
            let duration = handle.start_time.elapsed();
            let bytes_transferred = *handle.bytes_transferred.lock().await;
            stats.insert(session_id.clone(), (duration, bytes_transferred));
        }
        
        stats
    }
}

impl PerformanceManager {
    pub fn new(max_bandwidth: u64, max_concurrent: usize) -> Self {
        Self {
            bandwidth_manager: BandwidthManager::new(max_bandwidth),
            adaptive_chunk_manager: AdaptiveChunkManager::new(),
            resume_manager: ResumeManager::new(),
            concurrent_manager: ConcurrentTransferManager::new(max_concurrent),
            stats: Arc::new(Mutex::new(NetworkStats {
                bytes_sent: 0,
                bytes_received: 0,
                packets_sent: 0,
                packets_received: 0,
                packets_lost: 0,
                average_latency: 0.0,
                current_bandwidth: 0.0,
                peak_bandwidth: 0.0,
                connection_time: Duration::new(0, 0),
                error_count: 0,
            })),
        }
    }
    
    // 获取带宽管理器
    pub fn bandwidth_manager(&self) -> &BandwidthManager {
        &self.bandwidth_manager
    }
    
    // 获取自适应块管理器
    pub fn adaptive_chunk_manager(&self) -> &AdaptiveChunkManager {
        &self.adaptive_chunk_manager
    }
    
    // 获取断点续传管理器
    pub fn resume_manager(&self) -> &ResumeManager {
        &self.resume_manager
    }
    
    // 获取并发传输管理器
    pub fn concurrent_manager(&self) -> &ConcurrentTransferManager {
        &self.concurrent_manager
    }
    
    // 更新网络统计
    pub async fn update_stats(&self, bytes_sent: u64, bytes_received: u64, latency: f64) {
        let mut stats = self.stats.lock().await;
        
        stats.bytes_sent += bytes_sent;
        stats.bytes_received += bytes_received;
        if bytes_sent > 0 {
            stats.packets_sent += 1;
        }
        if bytes_received > 0 {
            stats.packets_received += 1;
        }
        
        // 更新平均延迟
        stats.average_latency = (stats.average_latency * 0.9) + (latency * 0.1);
        
        // 更新当前带宽
        let current_bandwidth = self.bandwidth_manager.get_current_bandwidth().await;
        stats.current_bandwidth = current_bandwidth;
        if current_bandwidth > stats.peak_bandwidth {
            stats.peak_bandwidth = current_bandwidth;
        }
        
        debug!("更新网络统计 - 发送: {} 字节, 接收: {} 字节, 延迟: {:.2} ms", 
               bytes_sent, bytes_received, latency);
    }
    
    // 记录错误
    pub async fn record_error(&self) {
        let mut stats = self.stats.lock().await;
        stats.error_count += 1;
        stats.packets_lost += 1;
    }
    
    // 获取网络统计
    pub async fn get_network_stats(&self) -> NetworkStats {
        self.stats.lock().await.clone()
    }
    
    // 优化传输参数
    pub async fn optimize_transfer_parameters(&self) -> TransferOptimization {
        let stats = self.stats.lock().await.clone();
        let chunk_size = self.adaptive_chunk_manager.get_optimal_chunk_size().await;
        let bandwidth = self.bandwidth_manager.get_current_bandwidth().await;
        
        // 基于网络状况推荐传输参数
        let recommended_concurrent = if stats.average_latency > 500.0 {
            2 // 高延迟网络，减少并发
        } else if stats.average_latency < 50.0 && bandwidth > 10_000_000.0 {
            8 // 低延迟高带宽，增加并发
        } else {
            4 // 默认并发数
        };
        
        let recommended_timeout = if stats.average_latency > 1000.0 {
            Duration::from_secs(TRANSFER_TIMEOUT * 2) // 高延迟网络，增加超时时间
        } else {
            Duration::from_secs(TRANSFER_TIMEOUT)
        };
        
        TransferOptimization {
            optimal_chunk_size: chunk_size,
            recommended_concurrent_transfers: recommended_concurrent,
            recommended_timeout,
            bandwidth_limit: bandwidth as u64,
            use_compression: stats.current_bandwidth < 1_000_000.0, // 低带宽时启用压缩
            enable_adaptive_sizing: true,
        }
    }
    
    // 定期维护和优化
    pub async fn periodic_maintenance(&self) {
        // 清理过期的断点续传状态
        self.resume_manager.cleanup_expired_states(24).await; // 24小时过期
        
        // 获取网络利用率并调整带宽
        let current_bandwidth = self.bandwidth_manager.get_current_bandwidth().await;
        let max_bandwidth = *self.bandwidth_manager.max_bandwidth.lock().await as f64;
        let utilization = if max_bandwidth > 0.0 {
            current_bandwidth / max_bandwidth
        } else {
            0.0
        };
        
        self.bandwidth_manager.adjust_bandwidth(utilization).await;
        
        info!("执行性能维护 - 带宽利用率: {:.1}%", utilization * 100.0);
    }
}

// 传输优化建议
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferOptimization {
    pub optimal_chunk_size: usize,
    pub recommended_concurrent_transfers: usize,
    pub recommended_timeout: Duration,
    pub bandwidth_limit: u64,
    pub use_compression: bool,
    pub enable_adaptive_sizing: bool,
}

impl Default for AdaptiveChunkManager {
    fn default() -> Self {
        Self::new()
    }
}

impl Default for ResumeManager {
    fn default() -> Self {
        Self::new()
    }
}
