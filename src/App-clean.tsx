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
  Activity
} from "lucide-react";
import { ToastProvider, useToast } from "@/components/ui/toast";
import { PerformanceMonitor } from "@/components/PerformanceMonitor";
import { ErrorHandling } from "@/components/ErrorHandling";
import { TransferStatus } from "@/components/TransferStatus";
import { SettingsPanel } from "@/components/SettingsPanel";
import { TestingPanel } from "@/components/TestingPanel";

// 模拟数据接口
interface Device {
  id: string;
  name: string;
  ip: string;
  port: number;
  status: 'Online' | 'Connected' | 'Connecting' | 'Offline';
}

interface FileInfo {
  name: string;
  size: number;
  path: string;
}

interface TransferSession {
  id: string;
  fileName: string;
  totalSize: number;
  transferredSize: number;
  speed: number;
  status: 'active' | 'paused' | 'completed' | 'failed';
}

function AppContent() {
  const [activeTab, setActiveTab] = useState<'transfer' | 'status' | 'performance' | 'errors' | 'settings' | 'testing'>('transfer');
  const [isP2PInitialized, setIsP2PInitialized] = useState(false);
  const [discoveredDevices, setDiscoveredDevices] = useState<Device[]>([]);
  const [connectedDevices, setConnectedDevices] = useState<Device[]>([]);
  const [selectedFiles, setSelectedFiles] = useState<FileInfo[]>([]);
  const [activeSessions, setActiveSessions] = useState<TransferSession[]>([]);
  const [isDiscovering, setIsDiscovering] = useState(false);
  const { addToast } = useToast();

  // 初始化P2P网络
  useEffect(() => {
    const initP2P = async () => {
      try {
        const deviceName = `我的设备-${Math.random().toString(36).substr(2, 6)}`;
        console.log('初始化P2P网络:', deviceName);
        setIsP2PInitialized(true);
        
        // 模拟发现一些设备
        setTimeout(() => {
          setDiscoveredDevices([
            {
              id: 'device-1',
              name: '测试设备-1',
              ip: '192.168.1.101',
              port: 8080,
              status: 'Online'
            },
            {
              id: 'device-2',
              name: '测试设备-2', 
              ip: '192.168.1.102',
              port: 8080,
              status: 'Online'
            }
          ]);
        }, 2000);

        addToast({
          type: 'success',
          title: 'P2P网络初始化成功',
          description: '开始搜索附近的设备...',
          duration: 3000
        });
      } catch (error) {
        console.error('P2P初始化失败:', error);
        addToast({
          type: 'error',
          title: '初始化失败',
          description: '无法初始化P2P网络',
          duration: 5000
        });
      }
    };

    initP2P();
  }, [addToast]);

  // 刷新设备列表
  const refreshDevices = async () => {
    setIsDiscovering(true);
    try {
      // 模拟设备发现
      await new Promise(resolve => setTimeout(resolve, 1000));
      
      const newDevices: Device[] = [
        {
          id: 'device-1',
          name: '测试设备-1',
          ip: '192.168.1.101',
          port: 8080,
          status: 'Online'
        },
        {
          id: 'device-2',
          name: '测试设备-2',
          ip: '192.168.1.102', 
          port: 8080,
          status: 'Online'
        },
        {
          id: 'device-3',
          name: '新发现设备',
          ip: '192.168.1.103',
          port: 8080,
          status: 'Online'
        }
      ];
      
      setDiscoveredDevices(newDevices);
      addToast({
        type: 'info',
        title: '设备刷新完成',
        description: `发现 ${newDevices.length} 个设备`,
        duration: 2000
      });
    } finally {
      setIsDiscovering(false);
    }
  };

  // 连接设备
  const connectToDevice = async (deviceId: string) => {
    const device = discoveredDevices.find(d => d.id === deviceId);
    if (!device) return;

    try {
      // 更新设备状态为连接中
      setDiscoveredDevices(prev => prev.map(d => 
        d.id === deviceId ? { ...d, status: 'Connecting' } : d
      ));

      // 模拟连接过程
      await new Promise(resolve => setTimeout(resolve, 2000));

      // 连接成功
      const connectedDevice = { ...device, status: 'Connected' as const };
      setDiscoveredDevices(prev => prev.map(d => 
        d.id === deviceId ? connectedDevice : d
      ));
      setConnectedDevices(prev => [...prev, connectedDevice]);

      addToast({
        type: 'success',
        title: '连接成功',
        description: `已连接到 ${device.name}`,
        duration: 3000
      });
    } catch (error) {
      // 连接失败，恢复原状态
      setDiscoveredDevices(prev => prev.map(d => 
        d.id === deviceId ? { ...d, status: 'Online' } : d
      ));
      
      addToast({
        type: 'error',
        title: '连接失败',
        description: `无法连接到 ${device.name}`,
        duration: 5000
      });
    }
  };

  // 选择文件
  const selectFiles = async () => {
    try {
      // 模拟文件选择
      const mockFiles: FileInfo[] = [
        {
          name: '示例文档.pdf',
          size: 2048000,
          path: '/path/to/file1.pdf'
        },
        {
          name: '图片.jpg',
          size: 1024000,
          path: '/path/to/file2.jpg'
        }
      ];

      setSelectedFiles(prev => [...prev, ...mockFiles]);
      
      addToast({
        type: 'success',
        title: '文件选择成功',
        description: `已选择 ${mockFiles.length} 个文件`,
        duration: 2000
      });
    } catch (error) {
      addToast({
        type: 'error',
        title: '文件选择失败',
        description: '无法选择文件',
        duration: 3000
      });
    }
  };

  // 开始传输
  const startTransfer = async (_targetDeviceId: string) => {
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
      const sessionId = `session-${Date.now()}`;
      const totalSize = selectedFiles.reduce((sum, file) => sum + file.size, 0);
      
      const newSession: TransferSession = {
        id: sessionId,
        fileName: selectedFiles[0].name,
        totalSize,
        transferredSize: 0,
        speed: 0,
        status: 'active'
      };

      setActiveSessions(prev => [...prev, newSession]);
      setSelectedFiles([]); // 清空已选文件

      // 模拟传输过程
      simulateTransfer(sessionId, totalSize);

      addToast({
        type: 'success',
        title: '传输开始',
        description: '文件传输已开始',
        duration: 3000
      });
    } catch (error) {
      addToast({
        type: 'error',
        title: '传输失败',
        description: '无法开始文件传输',
        duration: 5000
      });
    }
  };

  // 模拟传输过程
  const simulateTransfer = (sessionId: string, totalSize: number) => {
    let transferred = 0;
    const chunkSize = totalSize / 20; // 分20步完成
    
    const interval = setInterval(() => {
      transferred += chunkSize;
      const progress = Math.min(transferred, totalSize);
      const speed = chunkSize; // 简化的速度计算
      
      setActiveSessions(prev => prev.map(session => 
        session.id === sessionId 
          ? { 
              ...session, 
              transferredSize: progress,
              speed,
              status: progress >= totalSize ? 'completed' : 'active'
            }
          : session
      ));
      
      if (progress >= totalSize) {
        clearInterval(interval);
        addToast({
          type: 'success',
          title: '传输完成',
          description: '文件传输已完成',
          duration: 3000
        });
      }
    }, 500);
  };

  // 格式化文件大小
  const formatFileSize = (bytes: number) => {
    if (bytes === 0) return '0 B';
    const k = 1024;
    const sizes = ['B', 'KB', 'MB', 'GB'];
    const i = Math.floor(Math.log(bytes) / Math.log(k));
    return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i];
  };

  return (
    <div className="min-h-screen bg-background">
      <div className="container mx-auto p-6 space-y-6">
        {/* 头部 */}
        <div className="flex items-center justify-between">
          <div>
            <h1 className="text-3xl font-bold tracking-tight">P2P 文件传输</h1>
            <p className="text-muted-foreground">安全、快速的点对点文件传输工具</p>
          </div>
          <div className="flex items-center gap-2">
            <Badge variant={isP2PInitialized ? "default" : "secondary"}>
              {isP2PInitialized ? '已初始化' : '初始化中'}
            </Badge>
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
        </div>

        {/* 标签页内容 */}
        {activeTab === 'transfer' && (
          <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
            {/* 设备发现 */}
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
                    onClick={refreshDevices}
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
                                {device.status === 'Online' && <CheckCircle className="h-3 w-3 mr-1 text-green-500" />}
                                {device.status === 'Connected' && <CheckCircle className="h-3 w-3 mr-1 text-blue-500" />}
                                {device.status === 'Connecting' && <Loader2 className="h-3 w-3 mr-1 animate-spin" />}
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
                            onClick={() => connectToDevice(device.id)}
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

            {/* 文件选择 */}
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
                  <Button onClick={selectFiles} variant="outline" className="w-full">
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
                              onClick={() => setSelectedFiles(prev => prev.filter((_, i) => i !== index))}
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
                              onClick={() => startTransfer(device.id)}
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

            {/* 传输进度 */}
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
                      const progressPercentage = (session.transferredSize / session.totalSize) * 100;
                      
                      return (
                        <div key={session.id}>
                          <div className="space-y-3">
                            <div className="flex items-center justify-between">
                              <div className="flex-1">
                                <div className="flex items-center gap-2 mb-1">
                                  <span className="text-sm font-medium">{session.fileName}</span>
                                  <Badge variant={session.status === 'completed' ? 'default' : 'secondary'}>
                                    {session.status === 'completed' && <CheckCircle className="h-3 w-3 mr-1" />}
                                    {session.status === 'failed' && <AlertCircle className="h-3 w-3 mr-1" />}
                                    {session.status === 'active' ? '传输中' : session.status}
                                  </Badge>
                                </div>
                                <p className="text-xs text-muted-foreground">
                                  {formatFileSize(session.transferredSize)} / {formatFileSize(session.totalSize)}
                                </p>
                              </div>
                            </div>
                            
                            {session.status !== 'completed' && session.status !== 'failed' && (
                              <div className="space-y-1">
                                <Progress value={progressPercentage} className="h-2" />
                                <div className="flex justify-between text-xs text-muted-foreground">
                                  <span>{progressPercentage.toFixed(1)}%</span>
                                  <span>
                                    {session.speed > 0 && `${formatFileSize(session.speed)}/s`}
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

        {activeTab === 'status' && <TransferStatus />}
        {activeTab === 'performance' && <PerformanceMonitor />}
        {activeTab === 'errors' && <ErrorHandling />}
        {activeTab === 'settings' && <SettingsPanel />}
        {activeTab === 'testing' && <TestingPanel />}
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
