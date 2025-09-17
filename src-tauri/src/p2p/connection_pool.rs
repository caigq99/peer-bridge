// 连接池管理器 - 优化公网连接性能
use std::collections::HashMap;
use std::net::{SocketAddr, TcpStream};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{RwLock, Semaphore};
use anyhow::{Result, anyhow};
use log::{info, warn, debug};

/// 连接池配置
#[derive(Debug, Clone)]
pub struct PoolConfig {
    /// 最大连接数
    pub max_connections: usize,
    /// 连接超时时间
    pub connection_timeout: Duration,
    /// 连接保持时间
    pub keep_alive_time: Duration,
    /// 最大重试次数
    pub max_retries: u32,
    /// 重试延迟
    pub retry_delay: Duration,
    /// 是否启用连接复用
    pub enable_pooling: bool,
}

impl Default for PoolConfig {
    fn default() -> Self {
        Self {
            max_connections: 10,
            connection_timeout: Duration::from_secs(10),
            keep_alive_time: Duration::from_secs(300), // 5分钟
            max_retries: 3,
            retry_delay: Duration::from_secs(1),
            enable_pooling: true,
        }
    }
}

/// 连接状态
#[derive(Debug, Clone)]
struct PooledConnection {
    stream: Arc<RwLock<TcpStream>>,
    created_at: Instant,
    last_used: Instant,
    usage_count: usize,
    is_healthy: bool,
}

/// 连接池管理器
pub struct ConnectionPool {
    connections: Arc<RwLock<HashMap<SocketAddr, Vec<PooledConnection>>>>,
    semaphore: Arc<Semaphore>,
    config: PoolConfig,
}

impl ConnectionPool {
    /// 创建新的连接池
    pub fn new(config: PoolConfig) -> Self {
        let semaphore = Arc::new(Semaphore::new(config.max_connections));
        Self {
            connections: Arc::new(RwLock::new(HashMap::new())),
            semaphore,
            config,
        }
    }

    /// 获取或创建连接
    pub async fn get_connection(&self, addr: SocketAddr) -> Result<TcpStream> {
        // 如果启用连接池，先尝试获取现有连接
        if self.config.enable_pooling {
            if let Some(conn) = self.get_pooled_connection(&addr).await? {
                debug!("使用池化连接: {}", addr);
                return Ok(conn);
            }
        }

        // 创建新连接（带重试）
        let conn = self.create_connection_with_retry(addr).await?;
        
        // 如果启用连接池，保存连接
        if self.config.enable_pooling {
            self.save_connection(addr, conn.try_clone()?).await?;
        }

        Ok(conn)
    }

    /// 从池中获取连接
    async fn get_pooled_connection(&self, addr: &SocketAddr) -> Result<Option<TcpStream>> {
        let mut connections = self.connections.write().await;
        
        if let Some(pool) = connections.get_mut(addr) {
            // 清理过期和不健康的连接
            let now = Instant::now();
            pool.retain(|conn| {
                conn.is_healthy && 
                now.duration_since(conn.created_at) < self.config.keep_alive_time
            });

            // 获取第一个可用连接
            if let Some(mut conn) = pool.pop() {
                conn.last_used = Instant::now();
                conn.usage_count += 1;
                
                // 检查连接是否仍然有效
                if self.is_connection_alive(&conn).await {
                    let stream = conn.stream.read().await;
                    return Ok(Some(stream.try_clone()?));
                } else {
                    debug!("连接已失效，创建新连接");
                }
            }
        }

        Ok(None)
    }

    /// 创建新连接（带重试机制）
    async fn create_connection_with_retry(&self, addr: SocketAddr) -> Result<TcpStream> {
        let mut last_error = None;
        
        for attempt in 1..=self.config.max_retries {
            debug!("尝试连接 {} (第 {}/{} 次)", addr, attempt, self.config.max_retries);
            
            // 获取信号量许可
            let _permit = self.semaphore.acquire().await?;
            
            match tokio::time::timeout(
                self.config.connection_timeout,
                self.connect_tcp(addr)
            ).await {
                Ok(Ok(stream)) => {
                    info!("✅ 成功连接到 {} (第 {} 次尝试)", addr, attempt);
                    return Ok(stream);
                }
                Ok(Err(e)) => {
                    warn!("连接失败 (第 {}/{} 次): {}", attempt, self.config.max_retries, e);
                    last_error = Some(e);
                }
                Err(_) => {
                    warn!("连接超时 (第 {}/{} 次)", attempt, self.config.max_retries);
                    last_error = Some(anyhow!("连接超时"));
                }
            }

            // 如果不是最后一次尝试，等待后重试
            if attempt < self.config.max_retries {
                let delay = self.config.retry_delay * attempt;
                tokio::time::sleep(delay).await;
            }
        }

        Err(last_error.unwrap_or_else(|| anyhow!("连接失败")))
    }

    /// 实际的 TCP 连接
    async fn connect_tcp(&self, addr: SocketAddr) -> Result<TcpStream> {
        let stream = tokio::net::TcpStream::connect(addr).await?;
        
        // 设置 TCP 选项
        stream.set_nodelay(true)?; // 禁用 Nagle 算法
        
        Ok(stream.into_std()?)
    }

    /// 保存连接到池中
    async fn save_connection(&self, addr: SocketAddr, stream: TcpStream) -> Result<()> {
        let mut connections = self.connections.write().await;
        
        let pooled = PooledConnection {
            stream: Arc::new(RwLock::new(stream)),
            created_at: Instant::now(),
            last_used: Instant::now(),
            usage_count: 0,
            is_healthy: true,
        };

        connections.entry(addr)
            .or_insert_with(Vec::new)
            .push(pooled);

        Ok(())
    }

    /// 检查连接是否存活
    async fn is_connection_alive(&self, conn: &PooledConnection) -> bool {
        // 简单的健康检查
        // 实际应该发送心跳包或使用 TCP Keep-Alive
        let now = Instant::now();
        now.duration_since(conn.last_used) < Duration::from_secs(30)
    }

    /// 清理过期连接
    pub async fn cleanup(&self) {
        let mut connections = self.connections.write().await;
        let now = Instant::now();
        
        for (addr, pool) in connections.iter_mut() {
            let before = pool.len();
            pool.retain(|conn| {
                now.duration_since(conn.created_at) < self.config.keep_alive_time &&
                conn.is_healthy
            });
            let after = pool.len();
            
            if before != after {
                debug!("清理 {} 的连接池: {} -> {}", addr, before, after);
            }
        }
        
        // 删除空池
        connections.retain(|_, pool| !pool.is_empty());
    }

    /// 获取连接池统计信息
    pub async fn get_stats(&self) -> PoolStats {
        let connections = self.connections.read().await;
        
        let total_connections: usize = connections.values()
            .map(|pool| pool.len())
            .sum();
        
        let total_usage: usize = connections.values()
            .flat_map(|pool| pool.iter())
            .map(|conn| conn.usage_count)
            .sum();

        PoolStats {
            total_connections,
            total_endpoints: connections.len(),
            total_usage,
            max_connections: self.config.max_connections,
        }
    }
}

/// 连接池统计信息
#[derive(Debug, Clone)]
pub struct PoolStats {
    pub total_connections: usize,
    pub total_endpoints: usize,
    pub total_usage: usize,
    pub max_connections: usize,
}

/// 连接重试策略
#[derive(Debug, Clone)]
pub enum RetryStrategy {
    /// 线性重试（固定延迟）
    Linear { delay: Duration },
    /// 指数退避
    Exponential { initial: Duration, max: Duration },
    /// 自定义重试延迟
    Custom(Vec<Duration>),
}

impl RetryStrategy {
    /// 获取第 n 次重试的延迟
    pub fn get_delay(&self, attempt: u32) -> Duration {
        match self {
            RetryStrategy::Linear { delay } => *delay,
            RetryStrategy::Exponential { initial, max } => {
                let delay = *initial * 2u32.pow(attempt.saturating_sub(1));
                std::cmp::min(delay, *max)
            }
            RetryStrategy::Custom(delays) => {
                let index = (attempt as usize).saturating_sub(1);
                delays.get(index).copied().unwrap_or(Duration::from_secs(1))
            }
        }
    }
}

/// 高级连接管理器
pub struct AdvancedConnectionManager {
    pool: ConnectionPool,
    retry_strategy: RetryStrategy,
    metrics: Arc<RwLock<ConnectionMetrics>>,
}

/// 连接指标
#[derive(Debug, Default, Clone)]
pub struct ConnectionMetrics {
    pub total_attempts: u64,
    pub successful_connections: u64,
    pub failed_connections: u64,
    pub total_retries: u64,
    pub average_latency_ms: f64,
}

impl AdvancedConnectionManager {
    pub fn new(config: PoolConfig, retry_strategy: RetryStrategy) -> Self {
        Self {
            pool: ConnectionPool::new(config),
            retry_strategy,
            metrics: Arc::new(RwLock::new(ConnectionMetrics::default())),
        }
    }

    /// 建立连接（带高级重试和指标收集）
    pub async fn connect(&self, addr: SocketAddr) -> Result<TcpStream> {
        let start = Instant::now();
        let mut metrics = self.metrics.write().await;
        metrics.total_attempts += 1;

        match self.pool.get_connection(addr).await {
            Ok(stream) => {
                let latency = start.elapsed().as_millis() as f64;
                metrics.successful_connections += 1;
                
                // 更新平均延迟
                let total = metrics.successful_connections as f64;
                metrics.average_latency_ms = 
                    (metrics.average_latency_ms * (total - 1.0) + latency) / total;
                
                info!("连接成功，延迟: {}ms", latency);
                Ok(stream)
            }
            Err(e) => {
                metrics.failed_connections += 1;
                Err(e)
            }
        }
    }

    /// 获取连接指标
    pub async fn get_metrics(&self) -> ConnectionMetrics {
        self.metrics.read().await.clone()
    }

    /// 定期维护任务
    pub async fn run_maintenance(&self) {
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            
            // 清理过期连接
            self.pool.cleanup().await;
            
            // 打印统计信息
            let stats = self.pool.get_stats().await;
            let metrics = self.get_metrics().await;
            
            info!("连接池状态: {:?}", stats);
            info!("连接指标: {:?}", metrics);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_connection_pool() {
        let config = PoolConfig::default();
        let pool = ConnectionPool::new(config);
        
        // 测试连接池基本功能
        let addr = "127.0.0.1:8080".parse().unwrap();
        
        // 注意：这个测试需要有实际的服务器监听
        // 在实际测试中应该 mock 或启动测试服务器
    }

    #[test]
    fn test_retry_strategy() {
        let linear = RetryStrategy::Linear { 
            delay: Duration::from_secs(2) 
        };
        assert_eq!(linear.get_delay(1), Duration::from_secs(2));
        assert_eq!(linear.get_delay(3), Duration::from_secs(2));

        let exponential = RetryStrategy::Exponential {
            initial: Duration::from_secs(1),
            max: Duration::from_secs(10),
        };
        assert_eq!(exponential.get_delay(1), Duration::from_secs(1));
        assert_eq!(exponential.get_delay(2), Duration::from_secs(2));
        assert_eq!(exponential.get_delay(3), Duration::from_secs(4));
        assert_eq!(exponential.get_delay(5), Duration::from_secs(10)); // 达到最大值
    }
}