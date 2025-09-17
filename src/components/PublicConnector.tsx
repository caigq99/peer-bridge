import React, { useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Switch } from '@/components/ui/switch';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { Badge } from '@/components/ui/badge';
import { Separator } from '@/components/ui/separator';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { useToast } from '@/components/ui/toast';
import {
  Globe,
  Wifi,
  Shield,
  Copy,
  RefreshCw,
  CheckCircle,
  XCircle,
  AlertCircle,
  Loader2,
  Share2,
  // Download,
  // Upload,
  Network,
  Router
  // Cloud
} from 'lucide-react';

interface PublicConnectionConfig {
  device_name: string;
  enable_ipv6: boolean;
  enable_nat_traversal: boolean;
  enable_upnp: boolean;
  enable_ddns: boolean;
  preferred_port: number;
  ddns_provider?: string;
  ddns_hostname?: string;
  ddns_token?: string;
}

interface SimpleConnectionInfo {
  device_id: string;
  device_name: string;
  ipv6_available: boolean;
  nat_type: string;
  upnp_available: boolean;
  public_ip?: string;
  connection_string: string;
  preferred_method: string;
}

export const PublicConnector: React.FC = () => {
  const [isInitialized, setIsInitialized] = useState(false);
  const [isLoading, setIsLoading] = useState(false);
  const [connectionInfo, setConnectionInfo] = useState<SimpleConnectionInfo | null>(null);
  const [remoteConnectionString, setRemoteConnectionString] = useState('');
  const { addToast } = useToast();
  
  // 配置状态
  const [config, setConfig] = useState<PublicConnectionConfig>({
    device_name: `设备-${Math.random().toString(36).substr(2, 6)}`,
    enable_ipv6: true,
    enable_nat_traversal: true,
    enable_upnp: true,
    enable_ddns: false,
    preferred_port: 8888,
  });

  // 初始化公网连接
  const initializePublicConnection = async () => {
    setIsLoading(true);
    try {
      const deviceId = await invoke<string>('init_public_connector', { config });
      
      // 获取连接信息
      const info = await invoke<SimpleConnectionInfo>('get_simple_connection_info');
      if (info) {
        setConnectionInfo(info);
        setIsInitialized(true);
        
        addToast({
          type: 'success',
          title: '公网连接初始化成功',
          description: `设备 ID: ${deviceId}`,
          duration: 5000
        });
      }
    } catch (error) {
      console.error('初始化失败:', error);
      addToast({
        type: 'error',
        title: '初始化失败',
        description: String(error),
        duration: 5000
      });
    } finally {
      setIsLoading(false);
    }
  };

  // 刷新连接信息
  const refreshConnectionInfo = async () => {
    setIsLoading(true);
    try {
      await invoke('refresh_public_endpoints');
      const info = await invoke<SimpleConnectionInfo>('get_simple_connection_info');
      if (info) {
        setConnectionInfo(info);
        addToast({
          type: 'success',
          title: '刷新成功',
          description: '连接信息已更新',
          duration: 3000
        });
      }
    } catch (error) {
      console.error('刷新失败:', error);
      addToast({
        type: 'error',
        title: '刷新失败',
        description: String(error),
        duration: 5000
      });
    } finally {
      setIsLoading(false);
    }
  };

  // 复制连接字符串
  const copyConnectionString = async () => {
    if (connectionInfo?.connection_string) {
      try {
        await navigator.clipboard.writeText(connectionInfo.connection_string);
        addToast({
          type: 'success',
          title: '复制成功',
          description: '连接字符串已复制到剪贴板',
          duration: 3000
        });
      } catch (error) {
        console.error('复制失败:', error);
      }
    }
  };

  // 连接到远程设备
  const connectToRemote = async () => {
    if (!remoteConnectionString) {
      addToast({
        type: 'warning',
        title: '请输入连接字符串',
        description: '需要对方的连接字符串才能连接',
        duration: 3000
      });
      return;
    }

    setIsLoading(true);
    try {
      // 先导入连接信息
      const remoteInfo = await invoke('import_connection_string', { 
        connectionStr: remoteConnectionString 
      });
      
      // 然后尝试连接
      const success = await invoke<boolean>('connect_public_peer', { 
        remoteInfo 
      });
      
      if (success) {
        addToast({
          type: 'success',
          title: '连接成功',
          description: '已建立公网连接',
          duration: 5000
        });
      }
    } catch (error) {
      console.error('连接失败:', error);
      addToast({
        type: 'error',
        title: '连接失败',
        description: String(error),
        duration: 5000
      });
    } finally {
      setIsLoading(false);
    }
  };

  // 获取连接方法图标
  const getMethodIcon = (method: string) => {
    switch (method) {
      case 'IPv6Direct':
        return <Globe className="h-4 w-4" />;
      case 'NatTraversal':
        return <Network className="h-4 w-4" />;
      case 'UPnPForward':
        return <Router className="h-4 w-4" />;
      case 'ManualForward':
        return <Shield className="h-4 w-4" />;
      default:
        return <Wifi className="h-4 w-4" />;
    }
  };

  // 获取 NAT 类型的显示样式
  const getNatTypeBadge = (natType: string) => {
    const variants: { [key: string]: "default" | "secondary" | "destructive" | "outline" } = {
      'OpenInternet': 'default',
      'FullCone': 'default',
      'RestrictedCone': 'secondary',
      'PortRestricted': 'outline',
      'Symmetric': 'destructive',
      'Unknown': 'outline'
    };
    
    return (
      <Badge variant={variants[natType] || 'outline'}>
        {natType}
      </Badge>
    );
  };

  return (
    <div className="space-y-6">
      {/* 标题和状态 */}
      <Card>
        <CardHeader>
          <div className="flex items-center justify-between">
            <div>
              <CardTitle className="flex items-center gap-2">
                <Globe className="h-5 w-5" />
                公网连接
              </CardTitle>
              <CardDescription>
                支持 IPv6、NAT 穿透、UPnP 等多种公网连接方式
              </CardDescription>
            </div>
            <div className="flex items-center gap-2">
              {isInitialized ? (
                <Badge variant="default" className="gap-1">
                  <CheckCircle className="h-3 w-3" />
                  已初始化
                </Badge>
              ) : (
                <Badge variant="outline" className="gap-1">
                  <XCircle className="h-3 w-3" />
                  未初始化
                </Badge>
              )}
            </div>
          </div>
        </CardHeader>
      </Card>

      <Tabs defaultValue="config" className="w-full">
        <TabsList className="grid w-full grid-cols-3">
          <TabsTrigger value="config">配置</TabsTrigger>
          <TabsTrigger value="status">状态</TabsTrigger>
          <TabsTrigger value="connect">连接</TabsTrigger>
        </TabsList>

        {/* 配置选项卡 */}
        <TabsContent value="config" className="space-y-4">
          <Card>
            <CardHeader>
              <CardTitle>连接配置</CardTitle>
              <CardDescription>配置公网连接选项</CardDescription>
            </CardHeader>
            <CardContent className="space-y-4">
              <div className="space-y-2">
                <Label htmlFor="device-name">设备名称</Label>
                <Input
                  id="device-name"
                  value={config.device_name}
                  onChange={(e) => setConfig({...config, device_name: e.target.value})}
                  placeholder="输入设备名称"
                  disabled={isInitialized}
                />
              </div>

              <div className="space-y-2">
                <Label htmlFor="port">端口</Label>
                <Input
                  id="port"
                  type="number"
                  value={config.preferred_port}
                  onChange={(e) => setConfig({...config, preferred_port: parseInt(e.target.value)})}
                  placeholder="8888"
                  disabled={isInitialized}
                />
              </div>

              <Separator />

              <div className="space-y-3">
                <div className="flex items-center justify-between">
                  <div className="space-y-0.5">
                    <Label>IPv6 直连</Label>
                    <p className="text-xs text-muted-foreground">使用 IPv6 地址直接连接</p>
                  </div>
                  <Switch
                    checked={config.enable_ipv6}
                    onCheckedChange={(checked) => setConfig({...config, enable_ipv6: checked})}
                    disabled={isInitialized}
                  />
                </div>

                <div className="flex items-center justify-between">
                  <div className="space-y-0.5">
                    <Label>NAT 穿透</Label>
                    <p className="text-xs text-muted-foreground">使用 STUN/TURN 穿透 NAT</p>
                  </div>
                  <Switch
                    checked={config.enable_nat_traversal}
                    onCheckedChange={(checked) => setConfig({...config, enable_nat_traversal: checked})}
                    disabled={isInitialized}
                  />
                </div>

                <div className="flex items-center justify-between">
                  <div className="space-y-0.5">
                    <Label>UPnP 自动转发</Label>
                    <p className="text-xs text-muted-foreground">自动配置路由器端口转发</p>
                  </div>
                  <Switch
                    checked={config.enable_upnp}
                    onCheckedChange={(checked) => setConfig({...config, enable_upnp: checked})}
                    disabled={isInitialized}
                  />
                </div>

                <div className="flex items-center justify-between">
                  <div className="space-y-0.5">
                    <Label>DDNS 支持</Label>
                    <p className="text-xs text-muted-foreground">使用动态域名服务</p>
                  </div>
                  <Switch
                    checked={config.enable_ddns}
                    onCheckedChange={(checked) => setConfig({...config, enable_ddns: checked})}
                    disabled={isInitialized}
                  />
                </div>
              </div>

              {config.enable_ddns && (
                <>
                  <Separator />
                  <div className="space-y-3">
                    <div className="space-y-2">
                      <Label>DDNS 提供商</Label>
                      <Select
                        value={config.ddns_provider}
                        onValueChange={(value) => setConfig({...config, ddns_provider: value})}
                        disabled={isInitialized}
                      >
                        <SelectTrigger>
                          <SelectValue placeholder="选择 DDNS 提供商" />
                        </SelectTrigger>
                        <SelectContent>
                          <SelectItem value="duckdns">DuckDNS (免费)</SelectItem>
                          <SelectItem value="noip">No-IP</SelectItem>
                        </SelectContent>
                      </Select>
                    </div>

                    <div className="space-y-2">
                      <Label>域名</Label>
                      <Input
                        value={config.ddns_hostname || ''}
                        onChange={(e) => setConfig({...config, ddns_hostname: e.target.value})}
                        placeholder="example.duckdns.org"
                        disabled={isInitialized}
                      />
                    </div>

                    <div className="space-y-2">
                      <Label>Token</Label>
                      <Input
                        type="password"
                        value={config.ddns_token || ''}
                        onChange={(e) => setConfig({...config, ddns_token: e.target.value})}
                        placeholder="DDNS Token"
                        disabled={isInitialized}
                      />
                    </div>
                  </div>
                </>
              )}

              <div className="flex gap-2">
                {!isInitialized ? (
                  <Button
                    onClick={initializePublicConnection}
                    disabled={isLoading}
                    className="flex-1"
                  >
                    {isLoading ? (
                      <>
                        <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                        初始化中...
                      </>
                    ) : (
                      '初始化连接'
                    )}
                  </Button>
                ) : (
                  <Button
                    onClick={refreshConnectionInfo}
                    disabled={isLoading}
                    variant="outline"
                    className="flex-1"
                  >
                    <RefreshCw className="mr-2 h-4 w-4" />
                    刷新信息
                  </Button>
                )}
              </div>
            </CardContent>
          </Card>
        </TabsContent>

        {/* 状态选项卡 */}
        <TabsContent value="status" className="space-y-4">
          <Card>
            <CardHeader>
              <CardTitle>连接状态</CardTitle>
              <CardDescription>当前公网连接信息</CardDescription>
            </CardHeader>
            <CardContent>
              {connectionInfo ? (
                <div className="space-y-4">
                  <div className="grid grid-cols-2 gap-4">
                    <div>
                      <p className="text-sm font-medium">设备名称</p>
                      <p className="text-sm text-muted-foreground">{connectionInfo.device_name}</p>
                    </div>
                    <div>
                      <p className="text-sm font-medium">设备 ID</p>
                      <p className="text-sm text-muted-foreground font-mono">
                        {connectionInfo.device_id.substring(0, 8)}...
                      </p>
                    </div>
                    <div>
                      <p className="text-sm font-medium">公网 IP</p>
                      <p className="text-sm text-muted-foreground">
                        {connectionInfo.public_ip || '未检测到'}
                      </p>
                    </div>
                    <div>
                      <p className="text-sm font-medium">NAT 类型</p>
                      {getNatTypeBadge(connectionInfo.nat_type)}
                    </div>
                  </div>

                  <Separator />

                  <div className="space-y-2">
                    <p className="text-sm font-medium">连接方法</p>
                    <div className="flex flex-wrap gap-2">
                      {connectionInfo.ipv6_available && (
                        <Badge variant="outline" className="gap-1">
                          <Globe className="h-3 w-3" />
                          IPv6
                        </Badge>
                      )}
                      {connectionInfo.nat_type !== 'Unknown' && (
                        <Badge variant="outline" className="gap-1">
                          <Network className="h-3 w-3" />
                          NAT 穿透
                        </Badge>
                      )}
                      {connectionInfo.upnp_available && (
                        <Badge variant="outline" className="gap-1">
                          <Router className="h-3 w-3" />
                          UPnP
                        </Badge>
                      )}
                    </div>
                  </div>

                  <div className="space-y-2">
                    <p className="text-sm font-medium">首选方法</p>
                    <div className="flex items-center gap-2">
                      {getMethodIcon(connectionInfo.preferred_method)}
                      <span className="text-sm">{connectionInfo.preferred_method}</span>
                    </div>
                  </div>

                  <Separator />

                  <div className="space-y-2">
                    <p className="text-sm font-medium">连接字符串</p>
                    <div className="flex gap-2">
                      <Input
                        value={connectionInfo.connection_string}
                        readOnly
                        className="font-mono text-xs"
                      />
                      <Button
                        size="icon"
                        variant="outline"
                        onClick={copyConnectionString}
                      >
                        <Copy className="h-4 w-4" />
                      </Button>
                    </div>
                    <p className="text-xs text-muted-foreground">
                      分享此字符串给对方以建立连接
                    </p>
                  </div>
                </div>
              ) : (
                <Alert>
                  <AlertCircle className="h-4 w-4" />
                  <AlertTitle>未初始化</AlertTitle>
                  <AlertDescription>
                    请先在配置页面初始化公网连接
                  </AlertDescription>
                </Alert>
              )}
            </CardContent>
          </Card>
        </TabsContent>

        {/* 连接选项卡 */}
        <TabsContent value="connect" className="space-y-4">
          <Card>
            <CardHeader>
              <CardTitle>连接到远程设备</CardTitle>
              <CardDescription>输入对方的连接字符串</CardDescription>
            </CardHeader>
            <CardContent className="space-y-4">
              <div className="space-y-2">
                <Label htmlFor="remote-connection">连接字符串</Label>
                <div className="flex gap-2">
                  <Input
                    id="remote-connection"
                    value={remoteConnectionString}
                    onChange={(e) => setRemoteConnectionString(e.target.value)}
                    placeholder="粘贴对方的连接字符串"
                    className="font-mono text-xs"
                  />
                </div>
                <p className="text-xs text-muted-foreground">
                  请向对方获取连接字符串并粘贴到这里
                </p>
              </div>

              <Button
                onClick={connectToRemote}
                disabled={isLoading || !remoteConnectionString}
                className="w-full"
              >
                {isLoading ? (
                  <>
                    <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                    连接中...
                  </>
                ) : (
                  <>
                    <Share2 className="mr-2 h-4 w-4" />
                    建立连接
                  </>
                )}
              </Button>
            </CardContent>
          </Card>

          {/* 连接说明 */}
          <Card>
            <CardHeader>
              <CardTitle>使用说明</CardTitle>
            </CardHeader>
            <CardContent className="space-y-3">
              <div className="flex gap-3">
                <div className="flex h-8 w-8 items-center justify-center rounded-full bg-primary/10 text-primary">
                  1
                </div>
                <div className="flex-1 space-y-1">
                  <p className="text-sm font-medium">初始化连接</p>
                  <p className="text-xs text-muted-foreground">
                    双方都需要先在配置页面初始化公网连接
                  </p>
                </div>
              </div>
              
              <div className="flex gap-3">
                <div className="flex h-8 w-8 items-center justify-center rounded-full bg-primary/10 text-primary">
                  2
                </div>
                <div className="flex-1 space-y-1">
                  <p className="text-sm font-medium">分享连接字符串</p>
                  <p className="text-xs text-muted-foreground">
                    从状态页面复制连接字符串，通过任何方式发送给对方
                  </p>
                </div>
              </div>
              
              <div className="flex gap-3">
                <div className="flex h-8 w-8 items-center justify-center rounded-full bg-primary/10 text-primary">
                  3
                </div>
                <div className="flex-1 space-y-1">
                  <p className="text-sm font-medium">建立连接</p>
                  <p className="text-xs text-muted-foreground">
                    粘贴对方的连接字符串并点击连接按钮
                  </p>
                </div>
              </div>
            </CardContent>
          </Card>
        </TabsContent>
      </Tabs>
    </div>
  );
};