import { useState, useEffect } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { useRealtimeUpdates } from '@/hooks/useRealtimeUpdates';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Progress } from '@/components/ui/progress';
import { Separator } from '@/components/ui/separator';
import {
  Activity,
  Wifi,
  Zap,
  AlertTriangle,
  TrendingUp,
  Monitor,
  RefreshCw,
  Download,
  Upload,
  Clock,
  HardDrive,
  Cpu
} from 'lucide-react';
import type { 
  NetworkStats, 
  ErrorStats, 
  SystemStatus, 
  TransferOptimization,
  PerformanceData 
} from '@/types/performance';

export function PerformanceMonitor() {
  const [performanceData, setPerformanceData] = useState<PerformanceData | null>(null);
  const [isLoading, setIsLoading] = useState(true);
  const [lastUpdated, setLastUpdated] = useState<Date | null>(null);
  const [autoRefresh, setAutoRefresh] = useState(true);
  const { subscribe, unsubscribe, setEnabled, triggerUpdate } = useRealtimeUpdates();

  // 格式化文件大小
  const formatBytes = (bytes: number): string => {
    if (bytes === 0) return '0 B';
    const k = 1024;
    const sizes = ['B', 'KB', 'MB', 'GB', 'TB'];
    const i = Math.floor(Math.log(bytes) / Math.log(k));
    return `${parseFloat((bytes / Math.pow(k, i)).toFixed(2))} ${sizes[i]}`;
  };

  // 格式化带宽速度
  const formatBandwidth = (bytesPerSecond: number): string => {
    return `${formatBytes(bytesPerSecond)}/s`;
  };

  // 格式化延迟
  const formatLatency = (ms: number): string => {
    if (ms < 1) return `${(ms * 1000).toFixed(0)}μs`;
    if (ms < 1000) return `${ms.toFixed(1)}ms`;
    return `${(ms / 1000).toFixed(2)}s`;
  };

  // 格式化时间间隔
  const formatDuration = (seconds: number): string => {
    const hours = Math.floor(seconds / 3600);
    const minutes = Math.floor((seconds % 3600) / 60);
    const secs = Math.floor(seconds % 60);
    
    if (hours > 0) return `${hours}h ${minutes}m ${secs}s`;
    if (minutes > 0) return `${minutes}m ${secs}s`;
    return `${secs}s`;
  };

  // 获取性能数据
  const fetchPerformanceData = async (): Promise<void> => {
    try {
      setIsLoading(true);
      
      const [networkStats, errorStats, systemStatus, optimization] = await Promise.all([
        invoke<NetworkStats | null>('get_network_stats'),
        invoke<ErrorStats | null>('get_error_stats'),
        invoke<SystemStatus>('get_system_status'),
        invoke<TransferOptimization | null>('get_transfer_optimization')
      ]);

      if (networkStats && errorStats && optimization) {
        const data: PerformanceData = {
          network_stats: networkStats,
          error_stats: errorStats,
          system_status: systemStatus,
          optimization,
          timestamp: Date.now()
        };
        
        setPerformanceData(data);
        setLastUpdated(new Date());
      }
    } catch (error) {
      console.error('获取性能数据失败:', error);
    } finally {
      setIsLoading(false);
    }
  };

  // 检测网络异常
  const detectAnomalies = async (): Promise<void> => {
    try {
      const anomaly = await invoke<string | null>('detect_network_anomaly');
      if (anomaly) {
        // 这里可以显示通知或警告
        console.warn('网络异常检测:', anomaly);
      }
    } catch (error) {
      console.error('网络异常检测失败:', error);
    }
  };

  // 执行系统维护
  const performMaintenance = async (): Promise<void> => {
    try {
      await invoke<boolean>('perform_maintenance');
      console.log('系统维护执行完成');
      // 维护完成后刷新数据
      await fetchPerformanceData();
    } catch (error) {
      console.error('系统维护失败:', error);
    }
  };

  // 设置实时更新
  useEffect(() => {
    // 初始加载数据
    fetchPerformanceData();
    detectAnomalies();
    
    // 订阅实时更新
    const updateCallback = async () => {
      await fetchPerformanceData();
      await detectAnomalies();
    };

    subscribe(
      'performance-monitor',
      updateCallback,
      {
        interval: 3000, // 3秒间隔
        enabled: autoRefresh,
        priority: 'high'
      }
    );

    // 组件卸载时取消订阅
    return () => {
      unsubscribe('performance-monitor');
    };
  }, [subscribe, unsubscribe]);

  // 处理自动刷新开关
  useEffect(() => {
    setEnabled('performance-monitor', autoRefresh);
  }, [setEnabled, autoRefresh]);

  if (isLoading && !performanceData) {
    return (
      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4 p-4">
        {[1, 2, 3, 4, 5, 6].map(i => (
          <Card key={i} className="animate-pulse">
            <CardHeader className="pb-2">
              <div className="h-4 bg-gray-200 rounded w-1/2"></div>
              <div className="h-3 bg-gray-200 rounded w-3/4"></div>
            </CardHeader>
            <CardContent>
              <div className="space-y-2">
                <div className="h-3 bg-gray-200 rounded"></div>
                <div className="h-3 bg-gray-200 rounded w-2/3"></div>
              </div>
            </CardContent>
          </Card>
        ))}
      </div>
    );
  }

  if (!performanceData) {
    return (
      <Card className="m-4">
        <CardContent className="p-6 text-center">
          <Monitor className="h-12 w-12 mx-auto mb-4 text-gray-400" />
          <p className="text-gray-500">暂无性能数据</p>
          <Button onClick={fetchPerformanceData} className="mt-4">
            <RefreshCw className="h-4 w-4 mr-2" />
            重新加载
          </Button>
        </CardContent>
      </Card>
    );
  }

  const { network_stats, error_stats, system_status, optimization } = performanceData;

  // 计算丢包率
  const packetLossRate = network_stats.packets_sent > 0 
    ? (network_stats.packets_lost / network_stats.packets_sent) * 100 
    : 0;

  // 计算网络利用率（简化）
  const networkUtilization = optimization.bandwidth_limit > 0 
    ? (network_stats.current_bandwidth / optimization.bandwidth_limit) * 100 
    : 0;

  return (
    <div className="space-y-6 p-4">
      {/* 头部控制 */}
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-2xl font-bold">性能监控</h2>
          <p className="text-muted-foreground">
            实时网络性能和系统状态监控
            {lastUpdated && (
              <span className="ml-2 text-xs">
                最后更新: {lastUpdated.toLocaleTimeString()}
              </span>
            )}
          </p>
        </div>
        <div className="flex items-center gap-2">
          <Button
            variant={autoRefresh ? "default" : "outline"}
            size="sm"
            onClick={() => setAutoRefresh(!autoRefresh)}
          >
            <Activity className="h-4 w-4 mr-1" />
            {autoRefresh ? "自动刷新" : "手动模式"}
          </Button>
          <Button 
            variant="outline" 
            size="sm" 
            onClick={() => triggerUpdate('performance-monitor')}
          >
            <RefreshCw className={`h-4 w-4 mr-1 ${isLoading ? 'animate-spin' : ''}`} />
            立即刷新
          </Button>
          <Button variant="outline" size="sm" onClick={performMaintenance}>
            <Cpu className="h-4 w-4 mr-1" />
            维护
          </Button>
        </div>
      </div>

      {/* 系统状态概览 */}
      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            <Monitor className="h-5 w-5" />
            系统状态
          </CardTitle>
        </CardHeader>
        <CardContent>
          <div className="grid grid-cols-2 md:grid-cols-4 gap-4">
            <div className="text-center">
              <div className={`inline-flex p-2 rounded-full ${
                system_status.network_initialized ? 'bg-green-100 text-green-600' : 'bg-red-100 text-red-600'
              }`}>
                <Wifi className="h-4 w-4" />
              </div>
              <p className="text-sm font-medium mt-2">网络状态</p>
              <p className={`text-xs ${
                system_status.network_initialized ? 'text-green-600' : 'text-red-600'
              }`}>
                {system_status.network_initialized ? '已初始化' : '未初始化'}
              </p>
            </div>
            
            <div className="text-center">
              <div className="bg-blue-100 text-blue-600 inline-flex p-2 rounded-full">
                <Activity className="h-4 w-4" />
              </div>
              <p className="text-sm font-medium mt-2">活跃连接</p>
              <p className="text-xs text-blue-600">{system_status.active_connections} 个</p>
            </div>
            
            <div className="text-center">
              <div className="bg-purple-100 text-purple-600 inline-flex p-2 rounded-full">
                <TrendingUp className="h-4 w-4" />
              </div>
              <p className="text-sm font-medium mt-2">传输任务</p>
              <p className="text-xs text-purple-600">{system_status.active_transfers} 个</p>
            </div>
            
            <div className="text-center">
              <div className={`inline-flex p-2 rounded-full ${
                system_status.total_errors > 0 ? 'bg-red-100 text-red-600' : 'bg-green-100 text-green-600'
              }`}>
                <AlertTriangle className="h-4 w-4" />
              </div>
              <p className="text-sm font-medium mt-2">错误计数</p>
              <p className={`text-xs ${
                system_status.total_errors > 0 ? 'text-red-600' : 'text-green-600'
              }`}>
                {system_status.total_errors} 个
              </p>
            </div>
          </div>
        </CardContent>
      </Card>

      {/* 网络性能指标 */}
      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
        {/* 带宽使用 */}
        <Card>
          <CardHeader className="pb-3">
            <CardTitle className="text-base flex items-center gap-2">
              <Zap className="h-4 w-4" />
              带宽使用
            </CardTitle>
          </CardHeader>
          <CardContent className="space-y-3">
            <div>
              <div className="flex justify-between items-center mb-1">
                <span className="text-sm text-muted-foreground">当前带宽</span>
                <span className="text-sm font-medium">
                  {formatBandwidth(network_stats.current_bandwidth)}
                </span>
              </div>
              <Progress value={Math.min(networkUtilization, 100)} className="h-2" />
              <div className="flex justify-between text-xs text-muted-foreground mt-1">
                <span>利用率: {networkUtilization.toFixed(1)}%</span>
                <span>峰值: {formatBandwidth(network_stats.peak_bandwidth)}</span>
              </div>
            </div>
            
            <Separator />
            
            <div className="grid grid-cols-2 gap-2 text-sm">
              <div>
                <div className="flex items-center gap-1 text-muted-foreground">
                  <Upload className="h-3 w-3" />
                  <span>上传</span>
                </div>
                <p className="font-medium">{formatBytes(network_stats.bytes_sent)}</p>
              </div>
              <div>
                <div className="flex items-center gap-1 text-muted-foreground">
                  <Download className="h-3 w-3" />
                  <span>下载</span>
                </div>
                <p className="font-medium">{formatBytes(network_stats.bytes_received)}</p>
              </div>
            </div>
          </CardContent>
        </Card>

        {/* 网络质量 */}
        <Card>
          <CardHeader className="pb-3">
            <CardTitle className="text-base flex items-center gap-2">
              <Activity className="h-4 w-4" />
              网络质量
            </CardTitle>
          </CardHeader>
          <CardContent className="space-y-3">
            <div>
              <div className="flex justify-between items-center mb-1">
                <span className="text-sm text-muted-foreground">延迟</span>
                <span className="text-sm font-medium">
                  {formatLatency(network_stats.average_latency)}
                </span>
              </div>
              <div className="flex items-center gap-2">
                <div className={`w-2 h-2 rounded-full ${
                  network_stats.average_latency < 50 ? 'bg-green-500' :
                  network_stats.average_latency < 100 ? 'bg-yellow-500' : 'bg-red-500'
                }`}></div>
                <span className="text-xs text-muted-foreground">
                  {network_stats.average_latency < 50 ? '优秀' :
                   network_stats.average_latency < 100 ? '良好' : '较差'}
                </span>
              </div>
            </div>

            <div>
              <div className="flex justify-between items-center mb-1">
                <span className="text-sm text-muted-foreground">丢包率</span>
                <span className="text-sm font-medium">{packetLossRate.toFixed(2)}%</span>
              </div>
              <Progress 
                value={Math.min(packetLossRate * 10, 100)} 
                className="h-2"
              />
            </div>

            <div className="grid grid-cols-2 gap-2 text-sm">
              <div>
                <span className="text-muted-foreground">发送包</span>
                <p className="font-medium">{network_stats.packets_sent.toLocaleString()}</p>
              </div>
              <div>
                <span className="text-muted-foreground">丢失包</span>
                <p className="font-medium text-red-600">{network_stats.packets_lost.toLocaleString()}</p>
              </div>
            </div>
          </CardContent>
        </Card>

        {/* 连接信息 */}
        <Card>
          <CardHeader className="pb-3">
            <CardTitle className="text-base flex items-center gap-2">
              <Clock className="h-4 w-4" />
              连接信息
            </CardTitle>
          </CardHeader>
          <CardContent className="space-y-3">
            <div>
              <span className="text-sm text-muted-foreground">连接时长</span>
              <p className="font-medium">{formatDuration(network_stats.connection_time)}</p>
            </div>

            <Separator />

            <div>
              <span className="text-sm text-muted-foreground">错误计数</span>
              <div className="flex items-center justify-between">
                <p className="font-medium">{network_stats.error_count}</p>
                <Badge variant={network_stats.error_count === 0 ? "secondary" : "destructive"}>
                  {network_stats.error_count === 0 ? "正常" : "有错误"}
                </Badge>
              </div>
            </div>

            <div>
              <span className="text-sm text-muted-foreground">错误率</span>
              <p className="font-medium">{(error_stats.error_rate * 100).toFixed(3)}%</p>
            </div>
          </CardContent>
        </Card>
      </div>

      {/* 传输优化建议 */}
      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            <HardDrive className="h-5 w-5" />
            传输优化建议
          </CardTitle>
          <CardDescription>
            基于当前网络状况的智能优化建议
          </CardDescription>
        </CardHeader>
        <CardContent>
          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
            <div>
              <span className="text-sm text-muted-foreground">最优块大小</span>
              <p className="font-medium">{formatBytes(optimization.optimal_chunk_size)}</p>
            </div>
            <div>
              <span className="text-sm text-muted-foreground">建议并发数</span>
              <p className="font-medium">{optimization.recommended_concurrent_transfers}</p>
            </div>
            <div>
              <span className="text-sm text-muted-foreground">超时时间</span>
              <p className="font-medium">{(optimization.recommended_timeout / 1000).toFixed(1)}s</p>
            </div>
            <div>
              <span className="text-sm text-muted-foreground">带宽限制</span>
              <p className="font-medium">{formatBandwidth(optimization.bandwidth_limit)}</p>
            </div>
            <div>
              <span className="text-sm text-muted-foreground">启用压缩</span>
              <Badge variant={optimization.use_compression ? "default" : "secondary"}>
                {optimization.use_compression ? "是" : "否"}
              </Badge>
            </div>
            <div>
              <span className="text-sm text-muted-foreground">自适应大小</span>
              <Badge variant={optimization.enable_adaptive_sizing ? "default" : "secondary"}>
                {optimization.enable_adaptive_sizing ? "启用" : "禁用"}
              </Badge>
            </div>
          </div>
        </CardContent>
      </Card>
    </div>
  );
}
