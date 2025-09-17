import { useState, useEffect } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { useRealtimeUpdates } from '@/hooks/useRealtimeUpdates';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Separator } from '@/components/ui/separator';
import { Switch } from '@/components/ui/switch';
import {
  AlertTriangle,
  CheckCircle,
  XCircle,
  RefreshCw,
  Settings,
  Bell,
  History,
  AlertCircle,
  Wifi,
  File,
  Shield,
  Server,
  Zap
} from 'lucide-react';
import type { 
  ErrorStats, 
  ErrorRecord, 
  NotificationEvent 
} from '@/types/performance';

export function ErrorHandling() {
  const [errorStats, setErrorStats] = useState<ErrorStats | null>(null);
  const [errorHistory, setErrorHistory] = useState<ErrorRecord[]>([]);
  const [notifications, setNotifications] = useState<NotificationEvent[]>([]);
  const [autoRecoveryEnabled, setAutoRecoveryEnabled] = useState(true);
  const [isLoading, setIsLoading] = useState(true);
  const [showResolved, setShowResolved] = useState(false);
  const { subscribe, unsubscribe, triggerUpdate } = useRealtimeUpdates();

  // 错误类型到图标的映射
  const getErrorIcon = (errorType: string) => {
    const type = errorType.toLowerCase();
    if (type.includes('network')) return <Wifi className="h-4 w-4" />;
    if (type.includes('file')) return <File className="h-4 w-4" />;
    if (type.includes('security') || type.includes('encryption')) return <Shield className="h-4 w-4" />;
    if (type.includes('system')) return <Server className="h-4 w-4" />;
    if (type.includes('transfer')) return <Zap className="h-4 w-4" />;
    return <AlertCircle className="h-4 w-4" />;
  };

  // 错误级别到颜色的映射
  const getErrorColor = (errorType: string) => {
    const type = errorType.toLowerCase();
    if (type.includes('network') || type.includes('connection')) return 'text-blue-500 bg-blue-50';
    if (type.includes('file')) return 'text-green-500 bg-green-50';
    if (type.includes('security') || type.includes('encryption')) return 'text-red-500 bg-red-50';
    if (type.includes('system')) return 'text-purple-500 bg-purple-50';
    if (type.includes('transfer')) return 'text-yellow-500 bg-yellow-50';
    return 'text-gray-500 bg-gray-50';
  };

  // 获取错误统计
  const fetchErrorStats = async () => {
    try {
      const stats = await invoke<ErrorStats | null>('get_error_stats');
      setErrorStats(stats);
    } catch (error) {
      console.error('获取错误统计失败:', error);
    }
  };

  // 获取错误历史
  const fetchErrorHistory = async (limit: number = 50) => {
    try {
      const history = await invoke<ErrorRecord[]>('get_error_history', { limit });
      setErrorHistory(history);
    } catch (error) {
      console.error('获取错误历史失败:', error);
    }
  };

  // 设置自动恢复
  const toggleAutoRecovery = async (enabled: boolean) => {
    try {
      await invoke<boolean>('set_auto_recovery', { enabled });
      setAutoRecoveryEnabled(enabled);
      
      // 添加通知
      const notification: NotificationEvent = {
        event_type: 'system',
        title: '自动恢复设置',
        message: `自动恢复已${enabled ? '启用' : '禁用'}`,
        level: 'info',
        timestamp: Date.now()
      };
      
      setNotifications(prev => [notification, ...prev.slice(0, 19)]); // 保留最近20条通知
    } catch (error) {
      console.error('设置自动恢复失败:', error);
    }
  };

  // 标记错误为已解决
  const markErrorResolved = async (timestamp: number) => {
    try {
      // 这里需要实现标记错误为已解决的逻辑
      // await invoke('mark_error_resolved', { timestamp });
      
      // 临时更新本地状态
      setErrorHistory(prev => 
        prev.map(error => 
          error.timestamp === timestamp 
            ? { ...error, resolved: true, resolution_time: Math.floor(Date.now() / 1000) }
            : error
        )
      );
      
      const notification: NotificationEvent = {
        event_type: 'error_resolved',
        title: '错误已解决',
        message: '错误已被标记为已解决',
        level: 'info',
        timestamp: Date.now()
      };
      
      setNotifications(prev => [notification, ...prev.slice(0, 19)]);
    } catch (error) {
      console.error('标记错误解决失败:', error);
    }
  };

  // 格式化时间
  const formatTime = (timestamp: number): string => {
    return new Date(timestamp * 1000).toLocaleString('zh-CN');
  };

  // 格式化相对时间
  const formatRelativeTime = (timestamp: number): string => {
    const now = Date.now();
    const time = timestamp * 1000;
    const diff = now - time;
    
    if (diff < 60000) return '刚刚';
    if (diff < 3600000) return `${Math.floor(diff / 60000)}分钟前`;
    if (diff < 86400000) return `${Math.floor(diff / 3600000)}小时前`;
    return `${Math.floor(diff / 86400000)}天前`;
  };

  // 初始化和实时更新设置
  useEffect(() => {
    const loadData = async () => {
      setIsLoading(true);
      await Promise.all([
        fetchErrorStats(),
        fetchErrorHistory()
      ]);
      setIsLoading(false);
    };
    
    loadData();
    
    // 订阅实时更新
    const updateCallback = async () => {
      await Promise.all([
        fetchErrorStats(),
        fetchErrorHistory()
      ]);
    };

    subscribe(
      'error-handling',
      updateCallback,
      {
        interval: 5000, // 5秒间隔，中等优先级
        enabled: true,
        priority: 'medium'
      }
    );
    
    return () => {
      unsubscribe('error-handling');
    };
  }, [subscribe, unsubscribe]);

  // 过滤错误历史
  const filteredHistory = errorHistory.filter(error => 
    showResolved || !error.resolved
  );

  if (isLoading) {
    return (
      <div className="space-y-6 p-4">
        <div className="animate-pulse space-y-4">
          <div className="h-8 bg-gray-200 rounded w-1/3"></div>
          <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
            <div className="h-32 bg-gray-200 rounded"></div>
            <div className="h-32 bg-gray-200 rounded"></div>
          </div>
          <div className="h-64 bg-gray-200 rounded"></div>
        </div>
      </div>
    );
  }

  return (
    <div className="space-y-6 p-4">
      {/* 头部 */}
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-2xl font-bold">错误处理</h2>
          <p className="text-muted-foreground">系统错误监控、处理和恢复</p>
        </div>
        <div className="flex items-center gap-2">
          <Button 
            variant="outline" 
            size="sm" 
            onClick={() => triggerUpdate('error-handling')}
          >
            <RefreshCw className="h-4 w-4 mr-1" />
            立即刷新
          </Button>
        </div>
      </div>

      {/* 错误统计概览 */}
      {errorStats && (
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-4">
          <Card>
            <CardContent className="p-4">
              <div className="flex items-center justify-between">
                <div>
                  <p className="text-sm text-muted-foreground">总错误数</p>
                  <p className="text-2xl font-bold">{errorStats.total_errors}</p>
                </div>
                <div className="p-2 bg-red-50 rounded-full">
                  <AlertTriangle className="h-4 w-4 text-red-500" />
                </div>
              </div>
              <div className="mt-2">
                <Badge variant={errorStats.total_errors === 0 ? "secondary" : "destructive"}>
                  错误率: {(errorStats.error_rate * 100).toFixed(2)}%
                </Badge>
              </div>
            </CardContent>
          </Card>

          <Card>
            <CardContent className="p-4">
              <div className="flex items-center justify-between">
                <div>
                  <p className="text-sm text-muted-foreground">网络错误</p>
                  <p className="text-2xl font-bold text-blue-600">{errorStats.network_errors}</p>
                </div>
                <div className="p-2 bg-blue-50 rounded-full">
                  <Wifi className="h-4 w-4 text-blue-500" />
                </div>
              </div>
            </CardContent>
          </Card>

          <Card>
            <CardContent className="p-4">
              <div className="flex items-center justify-between">
                <div>
                  <p className="text-sm text-muted-foreground">文件错误</p>
                  <p className="text-2xl font-bold text-green-600">{errorStats.file_errors}</p>
                </div>
                <div className="p-2 bg-green-50 rounded-full">
                  <File className="h-4 w-4 text-green-500" />
                </div>
              </div>
            </CardContent>
          </Card>

          <Card>
            <CardContent className="p-4">
              <div className="flex items-center justify-between">
                <div>
                  <p className="text-sm text-muted-foreground">安全错误</p>
                  <p className="text-2xl font-bold text-purple-600">{errorStats.encryption_errors}</p>
                </div>
                <div className="p-2 bg-purple-50 rounded-full">
                  <Shield className="h-4 w-4 text-purple-500" />
                </div>
              </div>
            </CardContent>
          </Card>
        </div>
      )}

      <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
        {/* 自动恢复设置 */}
        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2">
              <Settings className="h-5 w-5" />
              恢复设置
            </CardTitle>
            <CardDescription>
              配置自动错误恢复选项
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-4">
            <div className="flex items-center justify-between">
              <div>
                <p className="font-medium">自动恢复</p>
                <p className="text-sm text-muted-foreground">
                  自动处理可恢复的错误
                </p>
              </div>
              <Switch
                checked={autoRecoveryEnabled}
                onCheckedChange={toggleAutoRecovery}
              />
            </div>

            <Separator />

            <div className="space-y-2">
              <p className="text-sm font-medium">恢复策略</p>
              <div className="space-y-1 text-xs text-muted-foreground">
                <p>• 网络连接错误: 指数退避重试</p>
                <p>• 文件传输错误: 断点续传</p>
                <p>• 临时错误: 自动重试 3 次</p>
                <p>• 严重错误: 需要手动处理</p>
              </div>
            </div>
          </CardContent>
        </Card>

        {/* 通知面板 */}
        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2">
              <Bell className="h-5 w-5" />
              通知 ({notifications.length})
            </CardTitle>
            <CardDescription>
              最近的系统通知和警告
            </CardDescription>
          </CardHeader>
          <CardContent>
            {notifications.length === 0 ? (
              <div className="text-center py-8 text-muted-foreground">
                <Bell className="h-12 w-12 mx-auto mb-4 opacity-50" />
                <p className="text-sm">暂无通知</p>
              </div>
            ) : (
              <div className="space-y-3 max-h-64 overflow-y-auto">
                {notifications.map((notification, index) => (
                  <div key={index} className="border rounded-lg p-3">
                    <div className="flex items-start justify-between">
                      <div className="flex-1">
                        <div className="flex items-center gap-2 mb-1">
                          <Badge 
                            variant={
                              notification.level === 'error' ? 'destructive' :
                              notification.level === 'warning' ? 'secondary' : 'default'
                            }
                          >
                            {notification.level}
                          </Badge>
                          <span className="text-sm font-medium">{notification.title}</span>
                        </div>
                        <p className="text-xs text-muted-foreground mb-1">
                          {notification.message}
                        </p>
                        <p className="text-xs text-muted-foreground">
                          {formatRelativeTime(Math.floor(notification.timestamp / 1000))}
                        </p>
                      </div>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </CardContent>
        </Card>

        {/* 快速统计 */}
        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2">
              <History className="h-5 w-5" />
              错误分类
            </CardTitle>
            <CardDescription>
              按类型统计的错误分布
            </CardDescription>
          </CardHeader>
          <CardContent>
            {errorStats ? (
              <div className="space-y-3">
                {[
                  { label: '协议错误', count: errorStats.protocol_errors, color: 'bg-orange-500' },
                  { label: '传输错误', count: errorStats.transfer_errors, color: 'bg-yellow-500' },
                  { label: '系统错误', count: errorStats.system_errors, color: 'bg-purple-500' },
                ].map((item, index) => (
                  <div key={index}>
                    <div className="flex justify-between items-center mb-1">
                      <span className="text-sm">{item.label}</span>
                      <span className="text-sm font-medium">{item.count}</span>
                    </div>
                    <div className="w-full bg-gray-200 rounded-full h-2">
                      <div
                        className={`${item.color} h-2 rounded-full`}
                        style={{
                          width: errorStats.total_errors > 0 
                            ? `${(item.count / errorStats.total_errors) * 100}%` 
                            : '0%'
                        }}
                      ></div>
                    </div>
                  </div>
                ))}
              </div>
            ) : (
              <p className="text-center text-muted-foreground">暂无数据</p>
            )}
          </CardContent>
        </Card>
      </div>

      {/* 错误历史 */}
      <Card>
        <CardHeader>
          <div className="flex items-center justify-between">
            <div>
              <CardTitle className="flex items-center gap-2">
                <History className="h-5 w-5" />
                错误历史 ({filteredHistory.length})
              </CardTitle>
              <CardDescription>
                系统错误的详细记录和处理状态
              </CardDescription>
            </div>
            <div className="flex items-center gap-2">
              <Button
                variant="outline"
                size="sm"
                onClick={() => setShowResolved(!showResolved)}
              >
                {showResolved ? '隐藏已解决' : '显示已解决'}
              </Button>
            </div>
          </div>
        </CardHeader>
        <CardContent>
          {filteredHistory.length === 0 ? (
            <div className="text-center py-12 text-muted-foreground">
              <CheckCircle className="h-12 w-12 mx-auto mb-4 text-green-500" />
              <h3 className="font-medium mb-2">系统运行正常</h3>
              <p className="text-sm">暂无错误记录</p>
            </div>
          ) : (
            <div className="space-y-4">
              {filteredHistory.map((error, index) => (
                <div key={index} className="border rounded-lg p-4">
                  <div className="flex items-start justify-between">
                    <div className="flex-1">
                      <div className="flex items-center gap-2 mb-2">
                        <div className={`p-1 rounded-full ${getErrorColor(error.context)}`}>
                          {getErrorIcon(error.context)}
                        </div>
                        <span className="font-medium">
                          {error.context || '未知错误'}
                        </span>
                        {error.session_id && (
                          <Badge variant="outline" className="text-xs">
                            会话: {error.session_id.substring(0, 8)}...
                          </Badge>
                        )}
                        <Badge variant={error.resolved ? "secondary" : "destructive"}>
                          {error.resolved ? (
                            <CheckCircle className="h-3 w-3 mr-1" />
                          ) : (
                            <XCircle className="h-3 w-3 mr-1" />
                          )}
                          {error.resolved ? '已解决' : '待处理'}
                        </Badge>
                      </div>

                      <div className="text-sm text-muted-foreground space-y-1">
                        <p>发生时间: {formatTime(error.timestamp)}</p>
                        {error.resolved && error.resolution_time && (
                          <p>解决时间: {formatTime(error.resolution_time)}</p>
                        )}
                      </div>
                    </div>

                    {!error.resolved && (
                      <Button
                        variant="outline"
                        size="sm"
                        onClick={() => markErrorResolved(error.timestamp)}
                      >
                        标记为已解决
                      </Button>
                    )}
                  </div>
                </div>
              ))}
            </div>
          )}
        </CardContent>
      </Card>
    </div>
  );
}
