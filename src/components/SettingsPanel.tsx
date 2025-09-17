import { useState, useEffect } from 'react';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Switch } from '@/components/ui/switch';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { Slider } from '@/components/ui/slider';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
// import { Textarea } from '@/components/ui/textarea';
import { invoke } from '@tauri-apps/api/core';
import { 
  Settings, 
  Wifi, 
  Shield, 
  HardDrive, 
  // Clock, 
  AlertTriangle,
  Save,
  RotateCcw,
  Info
} from 'lucide-react';

interface PerformanceSettings {
  max_bandwidth: number; // MB/s
  max_concurrent_transfers: number;
  chunk_size: number; // KB
  adaptive_chunk_size: boolean;
  compression_enabled: boolean;
  encryption_enabled: boolean;
  network_timeout: number; // seconds
}

interface ErrorHandlingSettings {
  auto_retry_enabled: boolean;
  max_retry_attempts: number;
  retry_delay: number; // seconds
  auto_resume_enabled: boolean;
  connection_recovery_enabled: boolean;
  error_notification_enabled: boolean;
  log_level: 'debug' | 'info' | 'warn' | 'error';
}

interface SecuritySettings {
  encryption_algorithm: 'aes256' | 'chacha20';
  key_refresh_interval: number; // minutes
  secure_handshake: boolean;
  verify_peer_identity: boolean;
  block_untrusted_devices: boolean;
}

interface StorageSettings {
  default_download_path: string;
  auto_cleanup_temp_files: boolean;
  max_storage_usage: number; // GB
  disk_space_warning_threshold: number; // percentage
  file_conflict_resolution: 'overwrite' | 'rename' | 'skip';
}

interface AllSettings {
  performance: PerformanceSettings;
  error_handling: ErrorHandlingSettings;
  security: SecuritySettings;
  storage: StorageSettings;
}

export function SettingsPanel() {
  const [settings, setSettings] = useState<AllSettings>({
    performance: {
      max_bandwidth: 10, // 10 MB/s
      max_concurrent_transfers: 3,
      chunk_size: 64, // 64 KB
      adaptive_chunk_size: true,
      compression_enabled: true,
      encryption_enabled: true,
      network_timeout: 30
    },
    error_handling: {
      auto_retry_enabled: true,
      max_retry_attempts: 3,
      retry_delay: 5,
      auto_resume_enabled: true,
      connection_recovery_enabled: true,
      error_notification_enabled: true,
      log_level: 'info'
    },
    security: {
      encryption_algorithm: 'aes256',
      key_refresh_interval: 60,
      secure_handshake: true,
      verify_peer_identity: true,
      block_untrusted_devices: false
    },
    storage: {
      default_download_path: '/Users/Downloads',
      auto_cleanup_temp_files: true,
      max_storage_usage: 100, // 100 GB
      disk_space_warning_threshold: 80,
      file_conflict_resolution: 'rename'
    }
  });

  const [originalSettings, setOriginalSettings] = useState<AllSettings>(settings);
  const [hasChanges, setHasChanges] = useState(false);
  const [isSaving, setIsSaving] = useState(false);

  // 加载设置
  const loadSettings = async () => {
    try {
      const config = await invoke<AllSettings>('get_application_settings');
      setSettings(config);
      setOriginalSettings(config);
      setHasChanges(false);
    } catch (error) {
      console.error('加载设置失败:', error);
    }
  };

  // 保存设置
  const saveSettings = async () => {
    setIsSaving(true);
    try {
      await invoke('save_application_settings', { settings });
      setOriginalSettings(settings);
      setHasChanges(false);
    } catch (error) {
      console.error('保存设置失败:', error);
    } finally {
      setIsSaving(false);
    }
  };

  // 重置设置
  const resetSettings = () => {
    setSettings(originalSettings);
    setHasChanges(false);
  };

  // 恢复默认设置
  const resetToDefaults = async () => {
    try {
      const defaults = await invoke<AllSettings>('get_default_settings');
      setSettings(defaults);
      setHasChanges(true);
    } catch (error) {
      console.error('获取默认设置失败:', error);
    }
  };

  // 选择下载文件夹
  const selectDownloadPath = async () => {
    try {
      const path = await invoke<string>('select_download_directory');
      if (path) {
        updateStorageSettings('default_download_path', path);
      }
    } catch (error) {
      console.error('选择文件夹失败:', error);
    }
  };

  // 更新性能设置
  const updatePerformanceSettings = (key: keyof PerformanceSettings, value: any) => {
    setSettings(prev => ({
      ...prev,
      performance: { ...prev.performance, [key]: value }
    }));
    setHasChanges(true);
  };

  // 更新错误处理设置
  const updateErrorHandlingSettings = (key: keyof ErrorHandlingSettings, value: any) => {
    setSettings(prev => ({
      ...prev,
      error_handling: { ...prev.error_handling, [key]: value }
    }));
    setHasChanges(true);
  };

  // 更新安全设置
  const updateSecuritySettings = (key: keyof SecuritySettings, value: any) => {
    setSettings(prev => ({
      ...prev,
      security: { ...prev.security, [key]: value }
    }));
    setHasChanges(true);
  };

  // 更新存储设置
  const updateStorageSettings = (key: keyof StorageSettings, value: any) => {
    setSettings(prev => ({
      ...prev,
      storage: { ...prev.storage, [key]: value }
    }));
    setHasChanges(true);
  };

  // 加载设置
  useEffect(() => {
    loadSettings();
  }, []);

  return (
    <div className="space-y-6">
      {/* 标题和控制按钮 */}
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-2">
          <Settings className="w-5 h-5" />
          <h2 className="text-xl font-semibold">应用设置</h2>
        </div>
        <div className="flex gap-2">
          {hasChanges && (
            <Button variant="outline" onClick={resetSettings}>
              <RotateCcw className="w-4 h-4 mr-1" />
              撤销更改
            </Button>
          )}
          <Button onClick={saveSettings} disabled={!hasChanges || isSaving}>
            <Save className="w-4 h-4 mr-1" />
            {isSaving ? '保存中...' : '保存设置'}
          </Button>
        </div>
      </div>

      <Tabs defaultValue="performance" className="w-full">
        <TabsList className="grid w-full grid-cols-4">
          <TabsTrigger value="performance" className="flex items-center gap-1">
            <Wifi className="w-4 h-4" />
            性能
          </TabsTrigger>
          <TabsTrigger value="errors" className="flex items-center gap-1">
            <AlertTriangle className="w-4 h-4" />
            错误处理
          </TabsTrigger>
          <TabsTrigger value="security" className="flex items-center gap-1">
            <Shield className="w-4 h-4" />
            安全
          </TabsTrigger>
          <TabsTrigger value="storage" className="flex items-center gap-1">
            <HardDrive className="w-4 h-4" />
            存储
          </TabsTrigger>
        </TabsList>

        {/* 性能设置 */}
        <TabsContent value="performance" className="space-y-4">
          <Card>
            <CardHeader>
              <CardTitle>网络性能</CardTitle>
              <CardDescription>配置传输性能相关参数</CardDescription>
            </CardHeader>
            <CardContent className="space-y-6">
              {/* 最大带宽 */}
              <div className="space-y-2">
                <div className="flex items-center justify-between">
                  <Label htmlFor="bandwidth">最大带宽 (MB/s)</Label>
                  <span className="text-sm text-muted-foreground">{settings.performance.max_bandwidth}</span>
                </div>
                <Slider
                  id="bandwidth"
                  min={1}
                  max={100}
                  step={1}
                  value={[settings.performance.max_bandwidth]}
                  onValueChange={(value) => updatePerformanceSettings('max_bandwidth', value[0])}
                />
              </div>

              {/* 最大并发传输 */}
              <div className="space-y-2">
                <div className="flex items-center justify-between">
                  <Label htmlFor="concurrent">最大并发传输</Label>
                  <span className="text-sm text-muted-foreground">{settings.performance.max_concurrent_transfers}</span>
                </div>
                <Slider
                  id="concurrent"
                  min={1}
                  max={10}
                  step={1}
                  value={[settings.performance.max_concurrent_transfers]}
                  onValueChange={(value) => updatePerformanceSettings('max_concurrent_transfers', value[0])}
                />
              </div>

              {/* 块大小 */}
              <div className="space-y-2">
                <div className="flex items-center justify-between">
                  <Label htmlFor="chunk-size">块大小 (KB)</Label>
                  <span className="text-sm text-muted-foreground">{settings.performance.chunk_size}</span>
                </div>
                <Slider
                  id="chunk-size"
                  min={16}
                  max={1024}
                  step={16}
                  value={[settings.performance.chunk_size]}
                  onValueChange={(value) => updatePerformanceSettings('chunk_size', value[0])}
                  disabled={settings.performance.adaptive_chunk_size}
                />
              </div>

              {/* 选项开关 */}
              <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                <div className="flex items-center justify-between">
                  <Label htmlFor="adaptive-chunk">自适应块大小</Label>
                  <Switch
                    id="adaptive-chunk"
                    checked={settings.performance.adaptive_chunk_size}
                    onCheckedChange={(checked) => updatePerformanceSettings('adaptive_chunk_size', checked)}
                  />
                </div>

                <div className="flex items-center justify-between">
                  <Label htmlFor="compression">启用压缩</Label>
                  <Switch
                    id="compression"
                    checked={settings.performance.compression_enabled}
                    onCheckedChange={(checked) => updatePerformanceSettings('compression_enabled', checked)}
                  />
                </div>

                <div className="flex items-center justify-between">
                  <Label htmlFor="encryption">启用加密</Label>
                  <Switch
                    id="encryption"
                    checked={settings.performance.encryption_enabled}
                    onCheckedChange={(checked) => updatePerformanceSettings('encryption_enabled', checked)}
                  />
                </div>
              </div>

              {/* 网络超时 */}
              <div className="space-y-2">
                <Label htmlFor="timeout">网络超时 (秒)</Label>
                <Input
                  id="timeout"
                  type="number"
                  min={5}
                  max={300}
                  value={settings.performance.network_timeout}
                  onChange={(e) => updatePerformanceSettings('network_timeout', parseInt(e.target.value))}
                />
              </div>
            </CardContent>
          </Card>
        </TabsContent>

        {/* 错误处理设置 */}
        <TabsContent value="errors" className="space-y-4">
          <Card>
            <CardHeader>
              <CardTitle>错误处理策略</CardTitle>
              <CardDescription>配置错误恢复和重试机制</CardDescription>
            </CardHeader>
            <CardContent className="space-y-6">
              {/* 重试设置 */}
              <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                <div className="flex items-center justify-between">
                  <Label htmlFor="auto-retry">自动重试</Label>
                  <Switch
                    id="auto-retry"
                    checked={settings.error_handling.auto_retry_enabled}
                    onCheckedChange={(checked) => updateErrorHandlingSettings('auto_retry_enabled', checked)}
                  />
                </div>

                <div className="flex items-center justify-between">
                  <Label htmlFor="auto-resume">自动恢复传输</Label>
                  <Switch
                    id="auto-resume"
                    checked={settings.error_handling.auto_resume_enabled}
                    onCheckedChange={(checked) => updateErrorHandlingSettings('auto_resume_enabled', checked)}
                  />
                </div>

                <div className="flex items-center justify-between">
                  <Label htmlFor="connection-recovery">连接恢复</Label>
                  <Switch
                    id="connection-recovery"
                    checked={settings.error_handling.connection_recovery_enabled}
                    onCheckedChange={(checked) => updateErrorHandlingSettings('connection_recovery_enabled', checked)}
                  />
                </div>

                <div className="flex items-center justify-between">
                  <Label htmlFor="error-notifications">错误通知</Label>
                  <Switch
                    id="error-notifications"
                    checked={settings.error_handling.error_notification_enabled}
                    onCheckedChange={(checked) => updateErrorHandlingSettings('error_notification_enabled', checked)}
                  />
                </div>
              </div>

              {/* 重试次数 */}
              <div className="space-y-2">
                <div className="flex items-center justify-between">
                  <Label htmlFor="max-retries">最大重试次数</Label>
                  <span className="text-sm text-muted-foreground">{settings.error_handling.max_retry_attempts}</span>
                </div>
                <Slider
                  id="max-retries"
                  min={1}
                  max={10}
                  step={1}
                  value={[settings.error_handling.max_retry_attempts]}
                  onValueChange={(value) => updateErrorHandlingSettings('max_retry_attempts', value[0])}
                  disabled={!settings.error_handling.auto_retry_enabled}
                />
              </div>

              {/* 重试延迟 */}
              <div className="space-y-2">
                <Label htmlFor="retry-delay">重试延迟 (秒)</Label>
                <Input
                  id="retry-delay"
                  type="number"
                  min={1}
                  max={60}
                  value={settings.error_handling.retry_delay}
                  onChange={(e) => updateErrorHandlingSettings('retry_delay', parseInt(e.target.value))}
                  disabled={!settings.error_handling.auto_retry_enabled}
                />
              </div>

              {/* 日志级别 */}
              <div className="space-y-2">
                <Label htmlFor="log-level">日志级别</Label>
                <Select
                  value={settings.error_handling.log_level}
                  onValueChange={(value) => updateErrorHandlingSettings('log_level', value)}
                >
                  <SelectTrigger>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="debug">Debug</SelectItem>
                    <SelectItem value="info">Info</SelectItem>
                    <SelectItem value="warn">Warning</SelectItem>
                    <SelectItem value="error">Error</SelectItem>
                  </SelectContent>
                </Select>
              </div>
            </CardContent>
          </Card>
        </TabsContent>

        {/* 安全设置 */}
        <TabsContent value="security" className="space-y-4">
          <Card>
            <CardHeader>
              <CardTitle>安全配置</CardTitle>
              <CardDescription>配置加密和安全验证选项</CardDescription>
            </CardHeader>
            <CardContent className="space-y-6">
              {/* 加密算法 */}
              <div className="space-y-2">
                <Label htmlFor="encryption-algorithm">加密算法</Label>
                <Select
                  value={settings.security.encryption_algorithm}
                  onValueChange={(value) => updateSecuritySettings('encryption_algorithm', value)}
                >
                  <SelectTrigger>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="aes256">AES-256-GCM</SelectItem>
                    <SelectItem value="chacha20">ChaCha20-Poly1305</SelectItem>
                  </SelectContent>
                </Select>
              </div>

              {/* 密钥刷新间隔 */}
              <div className="space-y-2">
                <div className="flex items-center justify-between">
                  <Label htmlFor="key-refresh">密钥刷新间隔 (分钟)</Label>
                  <span className="text-sm text-muted-foreground">{settings.security.key_refresh_interval}</span>
                </div>
                <Slider
                  id="key-refresh"
                  min={5}
                  max={240}
                  step={5}
                  value={[settings.security.key_refresh_interval]}
                  onValueChange={(value) => updateSecuritySettings('key_refresh_interval', value[0])}
                />
              </div>

              {/* 安全选项 */}
              <div className="grid grid-cols-1 gap-4">
                <div className="flex items-center justify-between">
                  <div>
                    <Label htmlFor="secure-handshake">安全握手</Label>
                    <p className="text-sm text-muted-foreground">启用加密握手协议</p>
                  </div>
                  <Switch
                    id="secure-handshake"
                    checked={settings.security.secure_handshake}
                    onCheckedChange={(checked) => updateSecuritySettings('secure_handshake', checked)}
                  />
                </div>

                <div className="flex items-center justify-between">
                  <div>
                    <Label htmlFor="verify-identity">验证设备身份</Label>
                    <p className="text-sm text-muted-foreground">验证对等设备身份</p>
                  </div>
                  <Switch
                    id="verify-identity"
                    checked={settings.security.verify_peer_identity}
                    onCheckedChange={(checked) => updateSecuritySettings('verify_peer_identity', checked)}
                  />
                </div>

                <div className="flex items-center justify-between">
                  <div>
                    <Label htmlFor="block-untrusted">阻止不信任设备</Label>
                    <p className="text-sm text-muted-foreground">自动阻止未知设备连接</p>
                  </div>
                  <Switch
                    id="block-untrusted"
                    checked={settings.security.block_untrusted_devices}
                    onCheckedChange={(checked) => updateSecuritySettings('block_untrusted_devices', checked)}
                  />
                </div>
              </div>
            </CardContent>
          </Card>
        </TabsContent>

        {/* 存储设置 */}
        <TabsContent value="storage" className="space-y-4">
          <Card>
            <CardHeader>
              <CardTitle>存储管理</CardTitle>
              <CardDescription>配置文件存储和管理选项</CardDescription>
            </CardHeader>
            <CardContent className="space-y-6">
              {/* 默认下载路径 */}
              <div className="space-y-2">
                <Label htmlFor="download-path">默认下载文件夹</Label>
                <div className="flex gap-2">
                  <Input
                    id="download-path"
                    value={settings.storage.default_download_path}
                    onChange={(e) => updateStorageSettings('default_download_path', e.target.value)}
                    readOnly
                  />
                  <Button variant="outline" onClick={selectDownloadPath}>
                    选择
                  </Button>
                </div>
              </div>

              {/* 存储限制 */}
              <div className="space-y-2">
                <div className="flex items-center justify-between">
                  <Label htmlFor="storage-limit">最大存储使用 (GB)</Label>
                  <span className="text-sm text-muted-foreground">{settings.storage.max_storage_usage}</span>
                </div>
                <Slider
                  id="storage-limit"
                  min={1}
                  max={1000}
                  step={1}
                  value={[settings.storage.max_storage_usage]}
                  onValueChange={(value) => updateStorageSettings('max_storage_usage', value[0])}
                />
              </div>

              {/* 磁盘空间警告阈值 */}
              <div className="space-y-2">
                <div className="flex items-center justify-between">
                  <Label htmlFor="disk-warning">磁盘空间警告阈值 (%)</Label>
                  <span className="text-sm text-muted-foreground">{settings.storage.disk_space_warning_threshold}</span>
                </div>
                <Slider
                  id="disk-warning"
                  min={50}
                  max={95}
                  step={5}
                  value={[settings.storage.disk_space_warning_threshold]}
                  onValueChange={(value) => updateStorageSettings('disk_space_warning_threshold', value[0])}
                />
              </div>

              {/* 文件冲突处理 */}
              <div className="space-y-2">
                <Label htmlFor="conflict-resolution">文件冲突处理</Label>
                <Select
                  value={settings.storage.file_conflict_resolution}
                  onValueChange={(value) => updateStorageSettings('file_conflict_resolution', value)}
                >
                  <SelectTrigger>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="overwrite">覆盖现有文件</SelectItem>
                    <SelectItem value="rename">自动重命名</SelectItem>
                    <SelectItem value="skip">跳过文件</SelectItem>
                  </SelectContent>
                </Select>
              </div>

              {/* 其他选项 */}
              <div className="flex items-center justify-between">
                <div>
                  <Label htmlFor="auto-cleanup">自动清理临时文件</Label>
                  <p className="text-sm text-muted-foreground">传输完成后自动删除临时文件</p>
                </div>
                <Switch
                  id="auto-cleanup"
                  checked={settings.storage.auto_cleanup_temp_files}
                  onCheckedChange={(checked) => updateStorageSettings('auto_cleanup_temp_files', checked)}
                />
              </div>
            </CardContent>
          </Card>
        </TabsContent>
      </Tabs>

      {/* 重置为默认值 */}
      <Card>
        <CardContent className="pt-6">
          <div className="flex items-center justify-between">
            <div>
              <h3 className="font-medium">重置为默认设置</h3>
              <p className="text-sm text-muted-foreground">
                将所有设置恢复为默认值，这将清除您的个人配置
              </p>
            </div>
            <Button variant="outline" onClick={resetToDefaults}>
              <Info className="w-4 h-4 mr-1" />
              恢复默认
            </Button>
          </div>
        </CardContent>
      </Card>
    </div>
  );
}
