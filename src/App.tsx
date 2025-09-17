import { useState, useEffect } from "react";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import { Separator } from "@/components/ui/separator";
import { Progress } from "@/components/ui/progress";
import {
  Wifi,
  Upload,
  Download,
  Settings,
  RefreshCw,
  Loader2,
  WifiOff,
  CheckCircle,
  AlertCircle,
  // Pause,
  // Play,
  X,
  Monitor,
  AlertTriangle,
  Activity,
  Globe
} from "lucide-react";
import { useDeviceStore } from "@/stores/deviceStore";
import { useTransferStore } from "@/stores/transferStore";
import { PerformanceMonitor } from "@/components/PerformanceMonitor";
import { ErrorHandling } from "@/components/ErrorHandling";
import { TransferStatus } from "@/components/TransferStatus";
import { SettingsPanel } from "@/components/SettingsPanel";
import { TestingPanel } from "@/components/TestingPanel";
import { PublicConnector } from "@/components/PublicConnector";
import { ToastProvider, useToast } from "@/components/ui/toast";
// import { LoadingOverlay } from "@/components/ui/loading";
// import { realtimeManager } from "@/hooks/useRealtimeUpdates";

function AppContent() {
  const [isInitialized, setIsInitialized] = useState(false);
  const [activeTab, setActiveTab] = useState<'transfer' | 'status' | 'performance' | 'errors' | 'settings' | 'testing' | 'public'>('transfer');
  const { addToast } = useToast();

  // 使用状态管理
  const {
    localDevice,
    discoveredDevices,
    connectedDevices,
    isDiscovering,
    isP2PInitialized,
    initP2PNetwork,
    refreshDiscoveredDevices,
    connectToDevice
  } = useDeviceStore();

  const {
    selectedFiles,
    activeSessions,
    selectFiles,
    removeFile,
    startTransfer
  } = useTransferStore();

  // 初始化P2P网络
  useEffect(() => {
    if (!isInitialized) {
      const deviceName = `我的设备-${Math.random().toString(36).substr(2, 6)}`;
      initP2PNetwork(deviceName).then(() => {
        console.log('P2P网络初始化完成');
        setIsInitialized(true);
      }).catch(error => {
        console.error('P2P网络初始化失败:', error);
      });
    }
  }, [initP2PNetwork, isInitialized]);

  // 定期刷新设备列表
  useEffect(() => {
    if (isP2PInitialized) {
      const interval = setInterval(() => {
        refreshDiscoveredDevices();
      }, 10000); // 每10秒刷新一次
      
      return () => clearInterval(interval);
    }
  }, [isP2PInitialized, refreshDiscoveredDevices]);


  const handleDeviceConnect = async (deviceId: string) => {
    try {
      await connectToDevice(deviceId);
      addToast({
        type: 'success',
        title: '连接成功',
        description: '已成功连接到设备',
        duration: 3000
      });
    } catch (error) {
      console.error('连接设备失败:', error);
      addToast({
        type: 'error',
        title: '连接失败',
        description: `无法连接到设备：${error}`,
        duration: 5000
      });
    }
  };

  const handleFileSelect = async () => {
    try {
      await selectFiles();
    } catch (error) {
      console.error('选择文件失败:', error);
    }
  };

  const handleStartTransfer = async (targetDeviceId: string) => {
    if (selectedFiles.length === 0) {
      addToast({
        type: 'warning',
        title: '没有选择文件',
        description: '请先选择要传输的文件',
        duration: 3000
      });
      return;
    }
    
    try {
      await startTransfer(targetDeviceId);
      addToast({
        type: 'success',
        title: '传输开始',
        description: '文件传输已开始',
        duration: 3000
      });
    } catch (error) {
      console.error('开始传输失败:', error);
      addToast({
        type: 'error',
        title: '传输失败',
        description: `开始传输失败: ${error}`,
        duration: 5000
      });
    }
  };

  const formatFileSize = (bytes: number) => {
    if (bytes === 0) return '0 B';
    const k = 1024;
    const sizes = ['B', 'KB', 'MB', 'GB'];
    const i = Math.floor(Math.log(bytes) / Math.log(k));
    return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i];
  };

  const getStatusIcon = (status: string) => {
    switch (status) {
      case 'Online': return <Wifi className="h-3 w-3 text-green-500" />;
      case 'Connected': return <CheckCircle className="h-3 w-3 text-blue-500" />;
      case 'Connecting': return <Loader2 className="h-3 w-3 animate-spin" />;
      case 'Offline': return <WifiOff className="h-3 w-3 text-gray-400" />;
      default: return <WifiOff className="h-3 w-3 text-gray-400" />;
    }
  };

  return (
    <div className="min-h-screen bg-background p-6">
      <div className="max-w-6xl mx-auto space-y-6">
        {/* Header */}
        <div className="flex items-center justify-between">
          <div>
            <h1 className="text-3xl font-bold tracking-tight">PeerBridge</h1>
            <p className="text-muted-foreground">安全、快速的点对点文件传输桥梁</p>
            {localDevice && (
              <p className="text-xs text-muted-foreground mt-1">
                本地设备: {localDevice.name} ({localDevice.ip})
              </p>
            )}
          </div>
          <div className="flex items-center gap-2">
            <Badge variant={isP2PInitialized ? "default" : "secondary"}>
              {isP2PInitialized ? '已初始化' : '初始化中'}
            </Badge>
            <Button variant="outline" size="icon">
              <Settings className="h-4 w-4" />
            </Button>
          </div>
        </div>

        {/* 标签页导航 */}
        <div className="flex items-center gap-1 border-b flex-wrap">
          <Button
            variant={activeTab === 'transfer' ? 'default' : 'ghost'}
            onClick={() => setActiveTab('transfer')}
            className="gap-2"
          >
            <Download className="h-4 w-4" />
            文件传输
          </Button>
          <Button
            variant={activeTab === 'status' ? 'default' : 'ghost'}
            onClick={() => setActiveTab('status')}
            className="gap-2"
          >
            <Upload className="h-4 w-4" />
            传输状态
          </Button>
          <Button
            variant={activeTab === 'performance' ? 'default' : 'ghost'}
            onClick={() => setActiveTab('performance')}
            className="gap-2"
          >
            <Monitor className="h-4 w-4" />
            性能监控
          </Button>
          <Button
            variant={activeTab === 'errors' ? 'default' : 'ghost'}
            onClick={() => setActiveTab('errors')}
            className="gap-2"
          >
            <AlertTriangle className="h-4 w-4" />
            错误处理
          </Button>
          <Button
            variant={activeTab === 'settings' ? 'default' : 'ghost'}
            onClick={() => setActiveTab('settings')}
            className="gap-2"
          >
            <Settings className="h-4 w-4" />
            设置
          </Button>
          <Button
            variant={activeTab === 'testing' ? 'default' : 'ghost'}
            onClick={() => setActiveTab('testing')}
            className="gap-2"
          >
            <Activity className="h-4 w-4" />
            测试
          </Button>
          <Button
            variant={activeTab === 'public' ? 'default' : 'ghost'}
            onClick={() => setActiveTab('public')}
            className="gap-2"
          >
            <Globe className="h-4 w-4" />
            公网连接
          </Button>
        </div>

        {/* 标签页内容 */}
        {activeTab === 'transfer' && (
          /* Main Content Grid */
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
          {/* Device Discovery */}
          <Card>
            <CardHeader>
              <CardTitle className="flex items-center gap-2">
                <Wifi className="h-5 w-5" />
                可用设备 ({discoveredDevices.length})
              </CardTitle>
              <CardDescription>
                自动发现局域网内的设备
              </CardDescription>
            </CardHeader>
            <CardContent>
              <div className="flex items-center justify-between mb-4">
                <Button 
                  variant="outline" 
                  size="sm"
                  onClick={refreshDiscoveredDevices}
                  disabled={isDiscovering}
                >
                  <RefreshCw className={`h-4 w-4 mr-1 ${isDiscovering ? 'animate-spin' : ''}`} />
                  刷新
                </Button>
              </div>
              
              {discoveredDevices.length === 0 ? (
                <div className="text-center py-8 text-muted-foreground">
                  <WifiOff className="h-12 w-12 mx-auto mb-4 opacity-50" />
                  <p className="text-sm">暂无发现设备</p>
                </div>
              ) : (
                <div className="space-y-3">
                  {discoveredDevices.map((device, index) => (
                    <div key={device.id}>
                      <div className="flex items-center justify-between p-3 hover:bg-muted/50 rounded-lg">
                        <div className="flex-1">
                          <div className="flex items-center gap-2 mb-1">
                            <span className="text-sm font-medium">{device.name}</span>
                            <Badge variant="outline" className="text-xs">
                              {getStatusIcon(device.status)}
                              {device.status}
                            </Badge>
                          </div>
                          <p className="text-xs text-muted-foreground">
                            {device.ip}:{device.port}
                          </p>
                        </div>
                        <Button
                          variant={device.status === 'Connected' ? 'secondary' : 'outline'}
                          size="sm"
                          onClick={() => handleDeviceConnect(device.id)}
                          disabled={device.status === 'Connecting'}
                        >
                          {device.status === 'Connected' ? '已连接' : '连接'}
                        </Button>
                      </div>
                      {index < discoveredDevices.length - 1 && <Separator />}
                    </div>
                  ))}
                </div>
              )}
            </CardContent>
          </Card>

          {/* File Selection */}
          <Card>
            <CardHeader>
              <CardTitle className="flex items-center gap-2">
                <Upload className="h-5 w-5" />
                文件选择 ({selectedFiles.length})
              </CardTitle>
              <CardDescription>
                选择要传输的文件或文件夹
              </CardDescription>
            </CardHeader>
            <CardContent>
              <div className="space-y-4">
                <Button onClick={handleFileSelect} variant="outline" className="w-full">
                  <Upload className="h-4 w-4 mr-2" />
                  选择文件
                </Button>
                
                {selectedFiles.length > 0 && (
                  <div className="space-y-2">
                    <div className="flex justify-between items-center">
                      <span className="text-sm font-medium">已选择文件</span>
                      <Badge variant="secondary">
                        总大小: {formatFileSize(selectedFiles.reduce((sum, f) => sum + f.size, 0))}
                      </Badge>
                    </div>
                    
                    <div className="max-h-32 overflow-y-auto space-y-1">
                      {selectedFiles.map((file, index) => (
                        <div key={index} className="flex items-center justify-between p-2 bg-muted/50 rounded">
                          <div className="flex-1 min-w-0">
                            <p className="text-sm font-medium truncate">{file.name}</p>
                            <p className="text-xs text-muted-foreground">{formatFileSize(file.size)}</p>
                          </div>
                          <Button
                            variant="ghost"
                            size="sm"
                            onClick={() => removeFile(index)}
                            className="h-6 w-6 p-0 hover:bg-destructive/10 hover:text-destructive"
                          >
                            <X className="h-3 w-3" />
                          </Button>
                        </div>
                      ))}
                    </div>
                    
                    {connectedDevices.length > 0 && (
                      <div className="space-y-2">
                        <p className="text-sm font-medium">发送到:</p>
                        {connectedDevices.map(device => (
                          <Button
                            key={device.id}
                            variant="default"
                            size="sm"
                            className="w-full"
                            onClick={() => handleStartTransfer(device.id)}
                          >
                            发送到 {device.name}
                          </Button>
                        ))}
                      </div>
                    )}
                  </div>
                )}
              </div>
            </CardContent>
          </Card>

          {/* Transfer Progress */}
          <Card>
            <CardHeader>
              <CardTitle className="flex items-center gap-2">
                <Download className="h-5 w-5" />
                传输进度 ({activeSessions.length})
              </CardTitle>
              <CardDescription>
                实时查看传输状态
              </CardDescription>
            </CardHeader>
            <CardContent>
              {activeSessions.length === 0 ? (
                <div className="text-center py-8 text-muted-foreground">
                  <Download className="h-12 w-12 mx-auto mb-4 opacity-50" />
                  <p className="text-sm">暂无传输任务</p>
                </div>
              ) : (
                <div className="space-y-4">
                  {activeSessions.map((session, index) => {
                    const progressPercentage = (session.progress.transferred_size / session.progress.total_size) * 100;
                    
                    return (
                      <div key={session.id}>
                        <div className="space-y-3">
                          <div className="flex items-center justify-between">
                            <div className="flex-1">
                              <div className="flex items-center gap-2 mb-1">
                                <span className="text-sm font-medium">{session.progress.file_name}</span>
                                <Badge variant={session.status === 'completed' ? 'default' : 'secondary'}>
                                  {session.status === 'completed' && <CheckCircle className="h-3 w-3 mr-1" />}
                                  {session.status === 'failed' && <AlertCircle className="h-3 w-3 mr-1" />}
                                  {session.status}
                                </Badge>
                              </div>
                              <p className="text-xs text-muted-foreground">
                                {formatFileSize(session.progress.transferred_size)} / {formatFileSize(session.progress.total_size)}
                              </p>
                            </div>
                          </div>
                          
                          {session.status !== 'completed' && session.status !== 'failed' && (
                            <div className="space-y-1">
                              <Progress value={progressPercentage} className="h-2" />
                              <div className="flex justify-between text-xs text-muted-foreground">
                                <span>{progressPercentage.toFixed(1)}%</span>
                                <span>
                                  {session.progress.speed > 0 && `${formatFileSize(session.progress.speed)}/s`}
                                </span>
                              </div>
                            </div>
                          )}
                        </div>
                        {index < activeSessions.length - 1 && <Separator className="mt-4" />}
                      </div>
                    );
                  })}
                </div>
              )}
            </CardContent>
          </Card>
        </div>
        )}

        {activeTab === 'status' && (
          <TransferStatus />
        )}

        {activeTab === 'performance' && (
          <PerformanceMonitor />
        )}

        {activeTab === 'errors' && (
          <ErrorHandling />
        )}

        {activeTab === 'settings' && (
          <SettingsPanel />
        )}

        {activeTab === 'testing' && (
          <TestingPanel />
        )}

        {activeTab === 'public' && (
          <PublicConnector />
        )}

      </div>
    </div>
  );
}

function App() {
  return (
    <ToastProvider>
      <AppContent />
    </ToastProvider>
  );
}

export default App;
