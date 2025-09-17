// 网络性能统计
export interface NetworkStats {
  bytes_sent: number;
  bytes_received: number;
  packets_sent: number;
  packets_received: number;
  packets_lost: number;
  average_latency: number; // 毫秒
  current_bandwidth: number; // 字节/秒
  peak_bandwidth: number;
  connection_time: number; // 秒
  error_count: number;
}

// 传输优化建议
export interface TransferOptimization {
  optimal_chunk_size: number;
  recommended_concurrent_transfers: number;
  recommended_timeout: number; // 毫秒
  bandwidth_limit: number;
  use_compression: boolean;
  enable_adaptive_sizing: boolean;
}

// 错误统计信息
export interface ErrorStats {
  total_errors: number;
  network_errors: number;
  file_errors: number;
  protocol_errors: number;
  encryption_errors: number;
  transfer_errors: number;
  system_errors: number;
  last_error_time: number;
  error_rate: number; // 错误率
}

// 错误记录
export interface ErrorRecord {
  timestamp: number;
  session_id?: string;
  error: TransferError;
  context: string;
  resolved: boolean;
  resolution_time?: number;
}

// 传输错误类型
export interface TransferError {
  [key: string]: any; // 由于错误类型是枚举，这里使用通用类型
}

// 系统状态
export interface SystemStatus {
  network_initialized: boolean;
  transfer_engine_initialized: boolean;
  active_connections: number;
  active_transfers: number;
  total_errors: number;
  current_bandwidth: number;
}

// 通知事件
export interface NotificationEvent {
  event_type: string;
  title: string;
  message: string;
  level: 'info' | 'warning' | 'error';
  timestamp: number;
}

// 性能监控实时数据
export interface PerformanceData {
  network_stats: NetworkStats;
  error_stats: ErrorStats;
  system_status: SystemStatus;
  optimization: TransferOptimization;
  timestamp: number;
}
