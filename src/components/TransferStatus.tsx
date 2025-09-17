import { useState, useEffect } from 'react';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Button } from '@/components/ui/button';
import { Progress } from '@/components/ui/progress';
import { Badge } from '@/components/ui/badge';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { invoke } from '@tauri-apps/api/core';
import { useRealtimeUpdates } from '@/hooks/useRealtimeUpdates';
import { 
  Download, 
  Upload, 
  Pause, 
  Play, 
  Square, 
  RefreshCw, 
  AlertTriangle,
  CheckCircle,
  Clock,
  Wifi,
  WifiOff
} from 'lucide-react';

interface TransferProgress {
  session_id: string;
  file_name: string;
  file_size: number;
  bytes_transferred: number;
  transfer_speed: number;
  eta_seconds: number;
  is_upload: boolean;
  status: 'active' | 'paused' | 'completed' | 'failed' | 'resumed';
}

interface NetworkStatus {
  is_connected: boolean;
  peer_count: number;
  last_seen: number;
  connection_quality: 'excellent' | 'good' | 'poor' | 'disconnected';
}

interface ResumeInfo {
  session_id: string;
  file_hash: string;
  completed_chunks: number;
  total_chunks: number;
  last_resume_time: number;
  resume_count: number;
}

export function TransferStatus() {
  const [activeTransfers, setActiveTransfers] = useState<TransferProgress[]>([]);
  const [networkStatus, setNetworkStatus] = useState<NetworkStatus>({
    is_connected: false,
    peer_count: 0,
    last_seen: 0,
    connection_quality: 'disconnected'
  });
  const [resumeData, setResumeData] = useState<ResumeInfo[]>([]);
  const [autoRefresh, setAutoRefresh] = useState(true);
  const { subscribe, unsubscribe, setEnabled } = useRealtimeUpdates();

  // 获取传输状态数据
  const fetchTransferData = async () => {
    try {
      const transfers = await invoke<TransferProgress[]>('get_active_transfers');
      setActiveTransfers(transfers);

      const network = await invoke<NetworkStatus>('get_network_status');
      setNetworkStatus(network);

      const resumes = await invoke<ResumeInfo[]>('get_resumable_transfers');
      setResumeData(resumes);
    } catch (error) {
      console.error('获取传输状态数据失败:', error);
    }
  };

  // 控制传输操作
  const handleTransferAction = async (sessionId: string, action: string) => {
    try {
      switch (action) {
        case 'pause':
          await invoke('pause_transfer', { sessionId });
          break;
        case 'resume':
          await invoke('resume_transfer', { sessionId });
          break;
        case 'cancel':
          await invoke('cancel_transfer', { sessionId });
          break;
        default:
          console.warn('未知的传输操作:', action);
      }
      // 刷新数据
      await fetchTransferData();
    } catch (error) {
      console.error(`传输操作 ${action} 失败:`, error);
    }
  };

  // 恢复断点续传
  const handleResumeTransfer = async (sessionId: string) => {
    try {
      await invoke('resume_interrupted_transfer', { sessionId });
      await fetchTransferData();
    } catch (error) {
      console.error('恢复传输失败:', error);
    }
  };

  // 格式化文件大小
  const formatFileSize = (bytes: number): string => {
    const units = ['B', 'KB', 'MB', 'GB', 'TB'];
    let index = 0;
    let size = bytes;
    
    while (size >= 1024 && index < units.length - 1) {
      size /= 1024;
      index++;
    }
    
    return `${size.toFixed(index === 0 ? 0 : 2)} ${units[index]}`;
  };

  // 格式化传输速度
  const formatSpeed = (bytesPerSecond: number): string => {
    return `${formatFileSize(bytesPerSecond)}/s`;
  };

  // 格式化剩余时间
  const formatETA = (seconds: number): string => {
    if (seconds < 60) return `${seconds}秒`;
    if (seconds < 3600) return `${Math.floor(seconds / 60)}分钟`;
    return `${Math.floor(seconds / 3600)}小时${Math.floor((seconds % 3600) / 60)}分钟`;
  };

  // 获取状态颜色和图标
  const getStatusInfo = (status: string) => {
    switch (status) {
      case 'active':
        return { color: 'bg-green-500', icon: <Play className="w-4 h-4" />, text: '传输中' };
      case 'paused':
        return { color: 'bg-yellow-500', icon: <Pause className="w-4 h-4" />, text: '已暂停' };
      case 'completed':
        return { color: 'bg-blue-500', icon: <CheckCircle className="w-4 h-4" />, text: '已完成' };
      case 'failed':
        return { color: 'bg-red-500', icon: <AlertTriangle className="w-4 h-4" />, text: '失败' };
      case 'resumed':
        return { color: 'bg-purple-500', icon: <RefreshCw className="w-4 h-4" />, text: '已恢复' };
      default:
        return { color: 'bg-gray-500', icon: <Clock className="w-4 h-4" />, text: '未知' };
    }
  };

  // 获取网络连接质量颜色
  const getQualityColor = (quality: string) => {
    switch (quality) {
      case 'excellent': return 'text-green-600';
      case 'good': return 'text-blue-600';
      case 'poor': return 'text-yellow-600';
      case 'disconnected': return 'text-red-600';
      default: return 'text-gray-600';
    }
  };

  // 设置实时更新
  useEffect(() => {
    // 初始加载数据
    fetchTransferData();
    
    // 订阅实时更新
    subscribe(
      'transfer-status',
      fetchTransferData,
      {
        interval: 1000, // 1秒间隔，高优先级
        enabled: autoRefresh,
        priority: 'high'
      }
    );

    // 组件卸载时取消订阅
    return () => {
      unsubscribe('transfer-status');
    };
  }, [subscribe, unsubscribe]);

  // 处理自动刷新开关
  useEffect(() => {
    setEnabled('transfer-status', autoRefresh);
  }, [setEnabled, autoRefresh]);

  return (
    <div className="space-y-6">
      {/* 网络状态卡片 */}
      <Card>
        <CardHeader className="pb-3">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2">
              {networkStatus.is_connected ? (
                <Wifi className="w-5 h-5 text-green-600" />
              ) : (
                <WifiOff className="w-5 h-5 text-red-600" />
              )}
              <CardTitle className="text-lg">网络状态</CardTitle>
            </div>
            <Badge variant={networkStatus.is_connected ? "default" : "destructive"}>
              {networkStatus.is_connected ? '已连接' : '未连接'}
            </Badge>
          </div>
        </CardHeader>
        <CardContent>
          <div className="grid grid-cols-2 md:grid-cols-4 gap-4 text-sm">
            <div>
              <div className="text-muted-foreground">连接设备</div>
              <div className="font-medium">{networkStatus.peer_count} 台</div>
            </div>
            <div>
              <div className="text-muted-foreground">连接质量</div>
              <div className={`font-medium capitalize ${getQualityColor(networkStatus.connection_quality)}`}>
                {networkStatus.connection_quality}
              </div>
            </div>
            <div>
              <div className="text-muted-foreground">最后活动</div>
              <div className="font-medium">
                {networkStatus.last_seen > 0 ? 
                  new Date(networkStatus.last_seen * 1000).toLocaleTimeString() : '无数据'}
              </div>
            </div>
            <div className="flex items-center gap-2">
              <Button
                variant="outline" 
                size="sm"
                onClick={() => setAutoRefresh(!autoRefresh)}
              >
                <RefreshCw className={`w-4 h-4 ${autoRefresh ? 'animate-spin' : ''}`} />
                自动刷新
              </Button>
            </div>
          </div>
        </CardContent>
      </Card>

      <Tabs defaultValue="active" className="w-full">
        <TabsList className="grid w-full grid-cols-2">
          <TabsTrigger value="active">活跃传输</TabsTrigger>
          <TabsTrigger value="resume">断点续传</TabsTrigger>
        </TabsList>

        {/* 活跃传输标签页 */}
        <TabsContent value="active" className="space-y-4">
          {activeTransfers.length === 0 ? (
            <Card>
              <CardContent className="py-8 text-center text-muted-foreground">
                暂无活跃的传输任务
              </CardContent>
            </Card>
          ) : (
            activeTransfers.map((transfer) => {
              const statusInfo = getStatusInfo(transfer.status);
              const progress = (transfer.bytes_transferred / transfer.file_size) * 100;
              
              return (
                <Card key={transfer.session_id}>
                  <CardHeader className="pb-3">
                    <div className="flex items-center justify-between">
                      <div className="flex items-center gap-2">
                        {transfer.is_upload ? 
                          <Upload className="w-4 h-4 text-blue-500" /> :
                          <Download className="w-4 h-4 text-green-500" />
                        }
                        <CardTitle className="text-base truncate">
                          {transfer.file_name}
                        </CardTitle>
                      </div>
                      <div className="flex items-center gap-2">
                        <Badge variant="secondary" className="flex items-center gap-1">
                          <div className={`w-2 h-2 rounded-full ${statusInfo.color}`} />
                          {statusInfo.text}
                        </Badge>
                      </div>
                    </div>
                    <CardDescription>
                      会话 ID: {transfer.session_id}
                    </CardDescription>
                  </CardHeader>
                  
                  <CardContent className="space-y-4">
                    {/* 进度条 */}
                    <div className="space-y-2">
                      <div className="flex justify-between text-sm">
                        <span>{formatFileSize(transfer.bytes_transferred)} / {formatFileSize(transfer.file_size)}</span>
                        <span>{progress.toFixed(1)}%</span>
                      </div>
                      <Progress value={progress} className="w-full" />
                    </div>

                    {/* 传输信息 */}
                    <div className="grid grid-cols-2 gap-4 text-sm">
                      <div>
                        <div className="text-muted-foreground">传输速度</div>
                        <div className="font-medium">{formatSpeed(transfer.transfer_speed)}</div>
                      </div>
                      <div>
                        <div className="text-muted-foreground">预计剩余</div>
                        <div className="font-medium">
                          {transfer.eta_seconds > 0 ? formatETA(transfer.eta_seconds) : '计算中...'}
                        </div>
                      </div>
                    </div>

                    {/* 控制按钮 */}
                    <div className="flex gap-2 pt-2">
                      {transfer.status === 'active' && (
                        <Button
                          variant="outline"
                          size="sm"
                          onClick={() => handleTransferAction(transfer.session_id, 'pause')}
                        >
                          <Pause className="w-4 h-4 mr-1" />
                          暂停
                        </Button>
                      )}
                      
                      {transfer.status === 'paused' && (
                        <Button
                          variant="outline"
                          size="sm"
                          onClick={() => handleTransferAction(transfer.session_id, 'resume')}
                        >
                          <Play className="w-4 h-4 mr-1" />
                          继续
                        </Button>
                      )}
                      
                      {['active', 'paused'].includes(transfer.status) && (
                        <Button
                          variant="destructive"
                          size="sm"
                          onClick={() => handleTransferAction(transfer.session_id, 'cancel')}
                        >
                          <Square className="w-4 h-4 mr-1" />
                          取消
                        </Button>
                      )}
                    </div>
                  </CardContent>
                </Card>
              );
            })
          )}
        </TabsContent>

        {/* 断点续传标签页 */}
        <TabsContent value="resume" className="space-y-4">
          {resumeData.length === 0 ? (
            <Card>
              <CardContent className="py-8 text-center text-muted-foreground">
                暂无可恢复的传输任务
              </CardContent>
            </Card>
          ) : (
            resumeData.map((resume) => {
              const progress = (resume.completed_chunks / resume.total_chunks) * 100;
              
              return (
                <Card key={resume.session_id}>
                  <CardHeader>
                    <div className="flex items-center justify-between">
                      <CardTitle className="text-base flex items-center gap-2">
                        <RefreshCw className="w-4 h-4 text-orange-500" />
                        断点续传任务
                      </CardTitle>
                      <Badge variant="outline">
                        重试 {resume.resume_count} 次
                      </Badge>
                    </div>
                    <CardDescription>
                      会话 ID: {resume.session_id}
                    </CardDescription>
                  </CardHeader>
                  
                  <CardContent className="space-y-4">
                    {/* 恢复进度 */}
                    <div className="space-y-2">
                      <div className="flex justify-between text-sm">
                        <span>已完成块: {resume.completed_chunks} / {resume.total_chunks}</span>
                        <span>{progress.toFixed(1)}%</span>
                      </div>
                      <Progress value={progress} className="w-full" />
                    </div>

                    {/* 文件信息 */}
                    <div className="grid grid-cols-1 gap-2 text-sm">
                      <div>
                        <span className="text-muted-foreground">文件哈希: </span>
                        <span className="font-mono text-xs">{resume.file_hash.substring(0, 16)}...</span>
                      </div>
                      <div>
                        <span className="text-muted-foreground">最后恢复: </span>
                        <span>{new Date(resume.last_resume_time * 1000).toLocaleString()}</span>
                      </div>
                    </div>

                    {/* 恢复按钮 */}
                    <Button
                      className="w-full"
                      onClick={() => handleResumeTransfer(resume.session_id)}
                    >
                      <RefreshCw className="w-4 h-4 mr-2" />
                      恢复传输
                    </Button>
                  </CardContent>
                </Card>
              );
            })
          )}
        </TabsContent>
      </Tabs>
    </div>
  );
}
