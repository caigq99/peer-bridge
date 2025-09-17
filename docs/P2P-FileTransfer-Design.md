# P2P 实时文件传输软件开发文档

## 项目概述

基于 Tauri 框架开发的跨平台 P2P 实时文件传输软件，支持局域网内设备间的快速、安全文件传输。

## 技术架构

### 前端技术栈
- **框架**: React 18 + TypeScript
- **UI组件库**: shadcn/ui (基于 Radix UI)
- **样式**: Tailwind CSS
- **图标**: Lucide React
- **状态管理**: Zustand
- **构建工具**: Vite 5
- **文件操作**: Tauri 2.0 APIs

### 后端技术栈
- **语言**: Rust
- **框架**: Tauri 2.0
- **网络框架**: tokio + async-std
- **P2P协议**: libp2p-rs 或自定义UDP/TCP协议
- **加密**: AES-256 + ECDH密钥交换
- **序列化**: serde + bincode
- **权限管理**: Tauri 2.0 Capabilities API

## Tauri 2.0 新特性

### 与 Tauri 1.x 的主要区别
- **更好的安全模型**: 采用 Capabilities 系统替代 allowlist
- **插件化架构**: 所有 API 都通过插件提供
- **更好的性能**: 优化的进程间通信
- **移动平台支持**: 原生支持 iOS 和 Android

### Capabilities 配置
在 `src-tauri/capabilities/main.json` 中定义所需权限：
```json
{
  "identifier": "main-capability",
  "description": "Capability for P2P file transfer",
  "windows": ["main"],
  "permissions": [
    "core:default",
    "fs:allow-read-file",
    "fs:allow-write-file",
    "fs:allow-read-dir",
    "fs:allow-create",
    "dialog:allow-open",
    "dialog:allow-save",
    "notification:allow-is-permission-granted",
    "notification:allow-request-permission",
    "notification:allow-notify",
    "shell:allow-open"
  ]
}
```

### 插件系统
使用 Tauri 2.0 的官方插件：
- **tauri-plugin-fs**: 文件系统操作
- **tauri-plugin-dialog**: 文件对话框
- **tauri-plugin-notification**: 系统通知
- **tauri-plugin-shell**: 系统命令执行

## 核心功能模块

### 1. 网络发现与连接模块

#### 功能点:
- [x] 局域网设备自动发现 (mDNS/Bonjour)
- [x] 设备列表实时更新
- [x] 连接状态管理
- [x] NAT穿透支持 (STUN/TURN)
- [x] 多网卡环境适配

#### 技术实现:
```rust
// Rust 后端 - 设备发现 (Tauri 2.0)
use tauri::{command, State, Manager};
use mdns::Record;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use serde::{Serialize, Deserialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Device {
    id: String,
    name: String,
    ip: String,
    port: u16,
    status: ConnectionStatus,
    capabilities: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
enum ConnectionStatus {
    Online,
    Offline,
    Connecting,
    Connected,
}

type DeviceState = Arc<Mutex<HashMap<String, Device>>>;

#[command]
async fn discover_devices(state: State<'_, DeviceState>) -> Result<Vec<Device>, String> {
    let devices = state.lock().map_err(|e| e.to_string())?;
    Ok(devices.values().cloned().collect())
}

#[command]
async fn connect_to_device(device_id: String, state: State<'_, DeviceState>) -> Result<bool, String> {
    let mut devices = state.lock().map_err(|e| e.to_string())?;
    if let Some(device) = devices.get_mut(&device_id) {
        device.status = ConnectionStatus::Connecting;
        // P2P 连接逻辑
        Ok(true)
    } else {
        Err("Device not found".to_string())
    }
}
```

### 2. 文件传输引擎

#### 功能点:
- [x] 多文件并发传输
- [x] 断点续传
- [x] 传输速度控制
- [x] 文件完整性校验 (SHA256)
- [x] 传输进度实时显示
- [x] 大文件分块传输
- [x] 传输队列管理

#### 技术实现:
```rust
// 文件传输核心结构
struct FileTransfer {
    session_id: String,
    file_info: FileInfo,
    chunks: Vec<FileChunk>,
    progress: TransferProgress,
    verification: FileVerification,
}

struct FileChunk {
    index: u32,
    size: u64,
    checksum: String,
    data: Vec<u8>,
}
```

### 3. 安全与加密模块

#### 功能点:
- [x] 端到端加密 (AES-256)
- [x] 密钥交换协议 (Diffie-Hellman)
- [x] 设备认证机制
- [x] 传输数据完整性验证
- [x] 访问权限控制

### 4. 用户界面模块

#### 主要界面:

##### 4.1 主界面
- 设备发现列表
- 在线设备状态显示
- 快速连接按钮
- 传输任务概览

##### 4.2 文件选择界面
- 文件/文件夹选择器
- 拖拽上传支持
- 批量选择功能
- 文件预览

##### 4.3 传输界面
- 实时传输进度
- 传输速度监控
- 传输队列管理
- 暂停/恢复/取消控制

##### 4.4 设置界面
- 网络配置
- 传输设置
- 安全选项
- 主题切换

### 5. 存储与缓存模块

#### 功能点:
- [x] 传输历史记录
- [x] 设备信任列表
- [x] 用户偏好设置
- [x] 临时文件管理
- [x] 缓存清理机制

## 核心功能规格

### 网络协议设计

#### 消息类型定义:
```rust
#[derive(Serialize, Deserialize)]
enum P2PMessage {
    // 发现协议
    DeviceAnnouncement { device_info: DeviceInfo },
    DeviceDiscovery,
    
    // 连接协议
    ConnectionRequest { device_id: String },
    ConnectionResponse { accepted: bool, session_key: String },
    
    // 文件传输协议
    FileTransferRequest { files: Vec<FileInfo> },
    FileTransferResponse { accepted: bool },
    FileChunk { session_id: String, chunk: FileChunk },
    ChunkAck { session_id: String, chunk_index: u32 },
    TransferComplete { session_id: String, checksum: String },
    
    // 控制协议
    PauseTransfer { session_id: String },
    ResumeTransfer { session_id: String },
    CancelTransfer { session_id: String },
}
```

### 文件传输流程

1. **连接建立阶段**
   - 设备发现与认证
   - 密钥交换
   - 权限确认

2. **文件传输准备**
   - 文件信息交换
   - 传输参数协商
   - 分块策略确定

3. **数据传输阶段**
   - 分块并发传输
   - 实时进度更新
   - 错误重传处理

4. **传输完成**
   - 数据完整性验证
   - 状态同步
   - 清理临时资源

## 性能优化策略

### 网络优化
- [x] 自适应传输窗口大小
- [x] 拥塞控制算法
- [x] 多连接负载均衡
- [x] 网络质量检测

### 内存优化
- [x] 流式文件读取
- [x] 内存映射文件
- [x] 智能缓存策略
- [x] 垃圾回收优化

### 磁盘I/O优化
- [x] 异步文件操作
- [x] 批量写入优化
- [x] 临时文件管理
- [x] 磁盘空间检测

## 平台兼容性

### 支持平台
- Windows 10/11
- macOS 10.15+
- Linux (Ubuntu 18.04+)

### 平台特定功能
- **Windows**: UWP通知，防火墙集成
- **macOS**: Spotlight集成，通知中心
- **Linux**: 桌面环境集成

## 安全考虑

### 数据安全
- 所有数据传输采用AES-256加密
- 密钥交换使用ECDH算法
- 支持证书固定防止中间人攻击

### 访问控制
- 设备白名单机制
- 传输确认机制
- 文件访问权限检查

### 隐私保护
- 本地数据加密存储
- 不上传任何用户数据
- 可选的匿名模式

## 开发计划

### Phase 1: 基础功能 (4-6周)
- [x] Tauri项目搭建
- [x] 基础UI框架
- [x] 设备发现机制
- [x] 简单文件传输

### Phase 2: 核心功能 (6-8周)
- [x] P2P传输协议
- [x] 加密安全机制
- [x] 断点续传
- [x] 进度管理

### Phase 3: 高级功能 (4-6周)
- [x] 性能优化
- [x] 错误处理
- [x] 用户体验优化
- [x] 跨平台适配

### Phase 4: 测试与发布 (2-4周)
- [x] 单元测试
- [x] 集成测试
- [x] 性能测试
- [x] 用户反馈收集

## 技术依赖

### Rust Crates
```toml
[dependencies]
# Tauri 2.0 核心依赖
tauri = { version = "2.0", features = ["devtools"] }
tauri-plugin-fs = "2.0"
tauri-plugin-dialog = "2.0"
tauri-plugin-notification = "2.0"
tauri-plugin-shell = "2.0"

# 网络和异步
tokio = { version = "1.35", features = ["full"] }
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"

# P2P 网络
mdns = "3.0"
libp2p = { version = "0.53", features = ["tcp", "mdns", "noise", "yamux", "gossipsub"] }

# 加密和安全
aes-gcm = "0.10"
sha2 = "0.10"
x25519-dalek = "2.0"
rand = "0.8"

# 序列化和工具
bincode = "1.3"
uuid = { version = "1.6", features = ["v4"] }
log = "0.4"
env_logger = "0.10"
thiserror = "1.0"
anyhow = "1.0"
```

### 前端依赖
```json
{
  "dependencies": {
    "@tauri-apps/api": "^2.0.0",
    "@tauri-apps/plugin-fs": "^2.0.0",
    "@tauri-apps/plugin-dialog": "^2.0.0",
    "@tauri-apps/plugin-notification": "^2.0.0",
    "@tauri-apps/plugin-shell": "^2.0.0",
    "react": "^18.2.0",
    "react-dom": "^18.2.0",
    "typescript": "^5.2.0",
    "vite": "^5.0.0",
    "@vitejs/plugin-react": "^4.2.0",
    "tailwindcss": "^3.4.0",
    "autoprefixer": "^10.4.16",
    "postcss": "^8.4.32",
    "zustand": "^4.4.7",
    "react-dropzone": "^14.2.3",
    "lucide-react": "^0.294.0",
    "clsx": "^2.0.0",
    "tailwind-merge": "^2.2.0",
    "@radix-ui/react-alert-dialog": "^1.0.5",
    "@radix-ui/react-avatar": "^1.0.4",
    "@radix-ui/react-button": "^1.0.4",
    "@radix-ui/react-card": "^1.0.4",
    "@radix-ui/react-dialog": "^1.0.5",
    "@radix-ui/react-dropdown-menu": "^2.0.6",
    "@radix-ui/react-progress": "^1.0.3",
    "@radix-ui/react-separator": "^1.0.3",
    "@radix-ui/react-switch": "^1.0.3",
    "@radix-ui/react-tabs": "^1.0.4",
    "@radix-ui/react-toast": "^1.1.5",
    "class-variance-authority": "^0.7.0",
    "cmdk": "^0.2.0"
  },
  "devDependencies": {
    "@types/react": "^18.2.45",
    "@types/react-dom": "^18.2.18",
    "@typescript-eslint/eslint-plugin": "^6.14.0",
    "@typescript-eslint/parser": "^6.14.0",
    "eslint": "^8.55.0",
    "eslint-plugin-react-hooks": "^4.6.0",
    "eslint-plugin-react-refresh": "^0.4.5"
  }
}
```

## 项目结构

```
p2p-file-transfer/
├── src-tauri/
│   ├── src/
│   │   ├── main.rs
│   │   ├── lib.rs
│   │   ├── commands/
│   │   │   ├── mod.rs
│   │   │   ├── p2p.rs
│   │   │   ├── files.rs
│   │   │   └── settings.rs
│   │   ├── p2p/
│   │   │   ├── mod.rs
│   │   │   ├── discovery.rs
│   │   │   ├── transfer.rs
│   │   │   ├── protocol.rs
│   │   │   └── swarm.rs
│   │   ├── security/
│   │   │   ├── mod.rs
│   │   │   ├── crypto.rs
│   │   │   └── auth.rs
│   │   ├── utils/
│   │   │   ├── mod.rs
│   │   │   ├── file.rs
│   │   │   └── network.rs
│   │   └── state.rs
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   ├── capabilities/
│   │   ├── main.json
│   │   └── migrated.json
│   └── icons/
├── src/
│   ├── components/
│   │   ├── ui/
│   │   │   ├── button.tsx
│   │   │   ├── card.tsx
│   │   │   ├── progress.tsx
│   │   │   └── dialog.tsx
│   │   ├── DeviceList.tsx
│   │   ├── FileSelector.tsx
│   │   ├── TransferProgress.tsx
│   │   ├── Settings.tsx
│   │   └── Layout.tsx
│   ├── hooks/
│   │   ├── useP2P.ts
│   │   ├── useFileTransfer.ts
│   │   ├── useSettings.ts
│   │   └── useTauri.ts
│   ├── stores/
│   │   ├── deviceStore.ts
│   │   ├── transferStore.ts
│   │   └── settingsStore.ts
│   ├── utils/
│   │   ├── fileUtils.ts
│   │   ├── formatUtils.ts
│   │   └── tauri.ts
│   ├── types/
│   │   ├── device.ts
│   │   ├── transfer.ts
│   │   └── p2p.ts
│   ├── styles/
│   │   └── globals.css
│   ├── App.tsx
│   ├── main.tsx
│   └── vite-env.d.ts
├── public/
├── package.json
├── vite.config.ts
├── tailwind.config.js
├── postcss.config.js
├── tsconfig.json
└── README.md
```

### Tauri 2.0 前端集成示例

#### main.rs (入口文件)
```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::Manager;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

mod commands;
mod p2p;
mod security;
mod utils;
mod state;

use commands::{discover_devices, connect_to_device, send_file, get_transfer_progress};
use state::AppState;

#[tokio::main]
async fn main() {
    let app_state = AppState::new();
    
    tauri::Builder::default()
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_shell::init())
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            discover_devices,
            connect_to_device,
            send_file,
            get_transfer_progress
        ])
        .setup(|app| {
            // 初始化 P2P 网络
            let handle = app.handle();
            tokio::spawn(async move {
                p2p::start_p2p_service(handle).await;
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

#### 前端 TypeScript 集成
```typescript
// src/utils/tauri.ts
import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import { readFile, writeFile } from '@tauri-apps/plugin-fs';
import { sendNotification } from '@tauri-apps/plugin-notification';

export interface Device {
  id: string;
  name: string;
  ip: string;
  port: number;
  status: 'Online' | 'Offline' | 'Connecting' | 'Connected';
  capabilities: string[];
}

export interface TransferProgress {
  sessionId: string;
  fileName: string;
  totalSize: number;
  transferredSize: number;
  speed: number;
  eta: number;
}

export class TauriP2PService {
  async discoverDevices(): Promise<Device[]> {
    return await invoke<Device[]>('discover_devices');
  }
  
  async connectToDevice(deviceId: string): Promise<boolean> {
    return await invoke<boolean>('connect_to_device', { deviceId });
  }
  
  async selectFiles(): Promise<string[]> {
    const selected = await open({
      multiple: true,
      filters: [{
        name: 'All Files',
        extensions: ['*']
      }]
    });
    return Array.isArray(selected) ? selected : selected ? [selected] : [];
  }
  
  async sendFile(filePath: string, targetDeviceId: string): Promise<string> {
    return await invoke<string>('send_file', { filePath, targetDeviceId });
  }
  
  async getTransferProgress(sessionId: string): Promise<TransferProgress> {
    return await invoke<TransferProgress>('get_transfer_progress', { sessionId });
  }
  
  async notifyTransferComplete(fileName: string): Promise<void> {
    await sendNotification({
      title: '文件传输完成',
      body: `${fileName} 传输完成`
    });
  }
}

export const p2pService = new TauriP2PService();
```

#### shadcn/ui 配置

首先初始化 shadcn/ui：
```bash
npx shadcn-ui@latest init
```

配置 `components.json`：
```json
{
  "$schema": "https://ui.shadcn.com/schema.json",
  "style": "default",
  "rsc": false,
  "tsx": true,
  "tailwind": {
    "config": "tailwind.config.js",
    "css": "src/styles/globals.css",
    "baseColor": "slate",
    "cssVariables": true
  },
  "aliases": {
    "components": "src/components",
    "utils": "src/lib/utils"
  }
}
```

安装所需组件：
```bash
npx shadcn-ui@latest add button card progress separator avatar badge toast alert-dialog dropdown-menu tabs switch
```

#### React 组件示例
```typescript
// src/components/DeviceList.tsx
import React, { useEffect, useState } from 'react';
import { p2pService, Device } from '../utils/tauri';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Badge } from '@/components/ui/badge';
import { Avatar, AvatarFallback } from '@/components/ui/avatar';
import { Separator } from '@/components/ui/separator';
import { 
  Wifi, 
  WifiOff, 
  Loader2, 
  Monitor, 
  Smartphone, 
  Tablet,
  RefreshCw
} from 'lucide-react';

interface DeviceListProps {
  onDeviceConnect: (device: Device) => void;
}

export const DeviceList: React.FC<DeviceListProps> = ({ onDeviceConnect }) => {
  const [devices, setDevices] = useState<Device[]>([]);
  const [loading, setLoading] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  
  const discoverDevices = async (isManualRefresh = false) => {
    if (isManualRefresh) {
      setRefreshing(true);
    } else {
      setLoading(true);
    }
    
    try {
      const discoveredDevices = await p2pService.discoverDevices();
      setDevices(discoveredDevices);
    } catch (error) {
      console.error('设备发现失败:', error);
    } finally {
      setLoading(false);
      setRefreshing(false);
    }
  };
  
  useEffect(() => {
    discoverDevices();
    const interval = setInterval(() => discoverDevices(), 10000);
    return () => clearInterval(interval);
  }, []);
  
  const handleConnect = async (device: Device) => {
    try {
      const success = await p2pService.connectToDevice(device.id);
      if (success) {
        onDeviceConnect(device);
      }
    } catch (error) {
      console.error('连接设备失败:', error);
    }
  };
  
  const getDeviceIcon = (capabilities: string[]) => {
    if (capabilities.includes('mobile')) return <Smartphone className="h-4 w-4" />;
    if (capabilities.includes('tablet')) return <Tablet className="h-4 w-4" />;
    return <Monitor className="h-4 w-4" />;
  };
  
  const getStatusBadge = (status: Device['status']) => {
    const variants = {
      'Online': { variant: 'default' as const, icon: <Wifi className="h-3 w-3 mr-1" /> },
      'Offline': { variant: 'secondary' as const, icon: <WifiOff className="h-3 w-3 mr-1" /> },
      'Connecting': { variant: 'outline' as const, icon: <Loader2 className="h-3 w-3 mr-1 animate-spin" /> },
      'Connected': { variant: 'default' as const, icon: <Wifi className="h-3 w-3 mr-1 text-green-500" /> },
    };
    const { variant, icon } = variants[status];
    return (
      <Badge variant={variant} className="text-xs">
        {icon}
        {status}
      </Badge>
    );
  };
  
  return (
    <Card className="w-full">
      <CardHeader className="pb-3">
        <div className="flex items-center justify-between">
          <CardTitle className="text-lg font-semibold">可用设备</CardTitle>
          <Button
            variant="outline"
            size="sm"
            onClick={() => discoverDevices(true)}
            disabled={refreshing}
            className="h-8"
          >
            <RefreshCw className={`h-4 w-4 mr-1 ${refreshing ? 'animate-spin' : ''}`} />
            刷新
          </Button>
        </div>
      </CardHeader>
      <CardContent>
        {loading && devices.length === 0 ? (
          <div className="flex items-center justify-center py-8 text-muted-foreground">
            <Loader2 className="h-6 w-6 mr-2 animate-spin" />
            正在搜索设备...
          </div>
        ) : devices.length === 0 ? (
          <div className="flex flex-col items-center justify-center py-8 text-muted-foreground">
            <WifiOff className="h-12 w-12 mb-4 opacity-50" />
            <p className="text-sm">未发现设备</p>
            <p className="text-xs mt-1">请确保设备在同一网络下</p>
          </div>
        ) : (
          <div className="space-y-3">
            {devices.map((device, index) => (
              <div key={device.id}>
                <div className="flex items-center space-x-4 p-3 hover:bg-muted/50 rounded-lg transition-colors">
                  <Avatar className="h-10 w-10">
                    <AvatarFallback className="bg-primary/10">
                      {getDeviceIcon(device.capabilities)}
                    </AvatarFallback>
                  </Avatar>
                  
                  <div className="flex-1 min-w-0">
                    <div className="flex items-center space-x-2 mb-1">
                      <p className="text-sm font-medium truncate">{device.name}</p>
                      {getStatusBadge(device.status)}
                    </div>
                    <p className="text-xs text-muted-foreground">
                      {device.ip}:{device.port}
                    </p>
                    {device.capabilities.length > 0 && (
                      <div className="flex flex-wrap gap-1 mt-1">
                        {device.capabilities.slice(0, 3).map((cap) => (
                          <Badge key={cap} variant="outline" className="text-xs px-1 py-0">
                            {cap}
                          </Badge>
                        ))}
                      </div>
                    )}
                  </div>
                  
                  <Button 
                    onClick={() => handleConnect(device)}
                    disabled={device.status !== 'Online'}
                    variant={device.status === 'Online' ? 'default' : 'secondary'}
                    size="sm"
                    className="shrink-0"
                  >
                    {device.status === 'Connecting' ? (
                      <Loader2 className="h-4 w-4 animate-spin" />
                    ) : device.status === 'Connected' ? (
                      '已连接'
                    ) : (
                      '连接'
                    )}
                  </Button>
                </div>
                {index < devices.length - 1 && <Separator className="my-1" />}
              </div>
            ))}
          </div>
        )}
      </CardContent>
    </Card>
  );
};
```

#### 文件选择组件
```typescript
// src/components/FileSelector.tsx
import React, { useState, useCallback } from 'react';
import { useDropzone } from 'react-dropzone';
import { p2pService } from '../utils/tauri';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Badge } from '@/components/ui/badge';
import { Progress } from '@/components/ui/progress';
import { 
  Upload, 
  File, 
  Image, 
  Video, 
  Music, 
  FileText, 
  X,
  FolderOpen,
  Download
} from 'lucide-react';

interface FileItem {
  path: string;
  name: string;
  size: number;
  type: string;
}

interface FileSelectorProps {
  onFilesSelect: (files: FileItem[]) => void;
  disabled?: boolean;
}

export const FileSelector: React.FC<FileSelectorProps> = ({ onFilesSelect, disabled }) => {
  const [selectedFiles, setSelectedFiles] = useState<FileItem[]>([]);
  const [uploading, setUploading] = useState(false);

  const getFileIcon = (type: string, name: string) => {
    if (type.startsWith('image/')) return <Image className="h-4 w-4 text-blue-500" />;
    if (type.startsWith('video/')) return <Video className="h-4 w-4 text-purple-500" />;
    if (type.startsWith('audio/')) return <Music className="h-4 w-4 text-green-500" />;
    if (name.endsWith('.txt') || name.endsWith('.md')) return <FileText className="h-4 w-4 text-gray-500" />;
    return <File className="h-4 w-4 text-gray-400" />;
  };

  const formatFileSize = (bytes: number) => {
    if (bytes === 0) return '0 B';
    const k = 1024;
    const sizes = ['B', 'KB', 'MB', 'GB'];
    const i = Math.floor(Math.log(bytes) / Math.log(k));
    return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i];
  };

  const onDrop = useCallback((acceptedFiles: File[]) => {
    const fileItems: FileItem[] = acceptedFiles.map(file => ({
      path: file.path || file.name,
      name: file.name,
      size: file.size,
      type: file.type
    }));
    
    setSelectedFiles(prev => [...prev, ...fileItems]);
  }, []);

  const { getRootProps, getInputProps, isDragActive } = useDropzone({ onDrop, disabled });

  const removeFile = (index: number) => {
    setSelectedFiles(prev => prev.filter((_, i) => i !== index));
  };

  const selectFilesFromDialog = async () => {
    try {
      const filePaths = await p2pService.selectFiles();
      // 这里需要从 Tauri 后端获取文件信息
      // const fileItems = await p2pService.getFileInfo(filePaths);
      // setSelectedFiles(prev => [...prev, ...fileItems]);
    } catch (error) {
      console.error('选择文件失败:', error);
    }
  };

  const handleSend = async () => {
    if (selectedFiles.length === 0) return;
    
    setUploading(true);
    try {
      onFilesSelect(selectedFiles);
      setSelectedFiles([]);
    } finally {
      setUploading(false);
    }
  };

  const totalSize = selectedFiles.reduce((sum, file) => sum + file.size, 0);

  return (
    <Card className="w-full">
      <CardHeader>
        <CardTitle className="flex items-center gap-2">
          <Upload className="h-5 w-5" />
          文件选择
        </CardTitle>
      </CardHeader>
      <CardContent className="space-y-4">
        <div
          {...getRootProps()}
          className={`border-2 border-dashed rounded-lg p-8 text-center transition-colors cursor-pointer ${
            isDragActive 
              ? 'border-primary bg-primary/5' 
              : 'border-muted-foreground/25 hover:border-muted-foreground/50'
          } ${disabled ? 'opacity-50 cursor-not-allowed' : ''}`}
        >
          <input {...getInputProps()} disabled={disabled} />
          <div className="flex flex-col items-center gap-2">
            <div className="p-3 rounded-full bg-muted">
              {isDragActive ? (
                <Download className="h-6 w-6 text-primary" />
              ) : (
                <Upload className="h-6 w-6 text-muted-foreground" />
              )}
            </div>
            <div className="space-y-1">
              <p className="text-sm font-medium">
                {isDragActive ? '放下文件到这里' : '拖放文件到这里'}
              </p>
              <p className="text-xs text-muted-foreground">或者点击下方按钮选择文件</p>
            </div>
          </div>
        </div>

        <div className="flex gap-2">
          <Button 
            variant="outline" 
            className="flex-1"
            onClick={selectFilesFromDialog}
            disabled={disabled}
          >
            <FolderOpen className="h-4 w-4 mr-2" />
            浏览文件
          </Button>
        </div>

        {selectedFiles.length > 0 && (
          <div className="space-y-3">
            <div className="flex items-center justify-between">
              <h4 className="text-sm font-medium">已选择文件 ({selectedFiles.length})</h4>
              <Badge variant="secondary" className="text-xs">
                总大小: {formatFileSize(totalSize)}
              </Badge>
            </div>
            
            <div className="space-y-2 max-h-60 overflow-y-auto">
              {selectedFiles.map((file, index) => (
                <div key={index} className="flex items-center justify-between p-2 bg-muted/50 rounded-md">
                  <div className="flex items-center gap-2 flex-1 min-w-0">
                    {getFileIcon(file.type, file.name)}
                    <div className="min-w-0 flex-1">
                      <p className="text-sm font-medium truncate">{file.name}</p>
                      <p className="text-xs text-muted-foreground">{formatFileSize(file.size)}</p>
                    </div>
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

            <Button 
              onClick={handleSend}
              disabled={uploading || disabled}
              className="w-full"
            >
              {uploading ? (
                <>
                  <div className="h-4 w-4 mr-2 animate-spin rounded-full border-2 border-transparent border-t-current" />
                  处理中...
                </>
              ) : (
                <>
                  <Upload className="h-4 w-4 mr-2" />
                  发送 {selectedFiles.length} 个文件
                </>
              )}
            </Button>
          </div>
        )}
      </CardContent>
    </Card>
  );
};
```

#### 传输进度组件
```typescript
// src/components/TransferProgress.tsx
import React, { useEffect, useState } from 'react';
import { p2pService, TransferProgress as TransferProgressType } from '../utils/tauri';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Progress } from '@/components/ui/progress';
import { Button } from '@/components/ui/button';
import { Badge } from '@/components/ui/badge';
import { Separator } from '@/components/ui/separator';
import { 
  Download, 
  Upload, 
  Pause, 
  Play, 
  X, 
  CheckCircle, 
  AlertCircle,
  Clock,
  Zap
} from 'lucide-react';

interface TransferItem extends TransferProgressType {
  id: string;
  direction: 'send' | 'receive';
  status: 'active' | 'paused' | 'completed' | 'failed';
}

interface TransferProgressProps {
  transfers: TransferItem[];
  onPauseTransfer: (id: string) => void;
  onResumeTransfer: (id: string) => void;
  onCancelTransfer: (id: string) => void;
}

export const TransferProgress: React.FC<TransferProgressProps> = ({
  transfers,
  onPauseTransfer,
  onResumeTransfer,
  onCancelTransfer
}) => {
  const formatSpeed = (bytesPerSecond: number) => {
    if (bytesPerSecond === 0) return '0 B/s';
    const k = 1024;
    const sizes = ['B/s', 'KB/s', 'MB/s', 'GB/s'];
    const i = Math.floor(Math.log(bytesPerSecond) / Math.log(k));
    return parseFloat((bytesPerSecond / Math.pow(k, i)).toFixed(1)) + ' ' + sizes[i];
  };

  const formatTime = (seconds: number) => {
    if (seconds === Infinity || isNaN(seconds)) return '未知';
    const hours = Math.floor(seconds / 3600);
    const minutes = Math.floor((seconds % 3600) / 60);
    const secs = Math.floor(seconds % 60);
    
    if (hours > 0) return `${hours}h ${minutes}m`;
    if (minutes > 0) return `${minutes}m ${secs}s`;
    return `${secs}s`;
  };

  const getStatusIcon = (status: TransferItem['status'], direction: TransferItem['direction']) => {
    if (status === 'completed') return <CheckCircle className="h-4 w-4 text-green-500" />;
    if (status === 'failed') return <AlertCircle className="h-4 w-4 text-red-500" />;
    if (status === 'paused') return <Pause className="h-4 w-4 text-yellow-500" />;
    return direction === 'send' ? 
      <Upload className="h-4 w-4 text-blue-500" /> : 
      <Download className="h-4 w-4 text-green-500" />;
  };

  const getStatusBadge = (status: TransferItem['status']) => {
    const variants = {
      'active': { variant: 'default' as const, text: '传输中' },
      'paused': { variant: 'secondary' as const, text: '已暂停' },
      'completed': { variant: 'outline' as const, text: '已完成' },
      'failed': { variant: 'destructive' as const, text: '失败' },
    };
    const { variant, text } = variants[status];
    return <Badge variant={variant} className="text-xs">{text}</Badge>;
  };

  if (transfers.length === 0) {
    return (
      <Card className="w-full">
        <CardContent className="py-8">
          <div className="flex flex-col items-center justify-center text-muted-foreground">
            <div className="p-3 rounded-full bg-muted mb-4">
              <Zap className="h-8 w-8" />
            </div>
            <p className="text-sm font-medium">暂无传输任务</p>
            <p className="text-xs mt-1">选择文件开始传输</p>
          </div>
        </CardContent>
      </Card>
    );
  }

  const activeTransfers = transfers.filter(t => t.status === 'active');
  const completedTransfers = transfers.filter(t => t.status === 'completed');
  const failedTransfers = transfers.filter(t => t.status === 'failed');

  return (
    <Card className="w-full">
      <CardHeader>
        <div className="flex items-center justify-between">
          <CardTitle className="text-lg font-semibold">传输进度</CardTitle>
          <div className="flex gap-2">
            {activeTransfers.length > 0 && (
              <Badge variant="default" className="text-xs">
                {activeTransfers.length} 正在进行
              </Badge>
            )}
            {completedTransfers.length > 0 && (
              <Badge variant="outline" className="text-xs">
                {completedTransfers.length} 已完成
              </Badge>
            )}
            {failedTransfers.length > 0 && (
              <Badge variant="destructive" className="text-xs">
                {failedTransfers.length} 失败
              </Badge>
            )}
          </div>
        </div>
      </CardHeader>
      <CardContent>
        <div className="space-y-4">
          {transfers.map((transfer, index) => {
            const progressPercentage = (transfer.transferredSize / transfer.totalSize) * 100;
            
            return (
              <div key={transfer.id}>
                <div className="space-y-3">
                  <div className="flex items-center justify-between">
                    <div className="flex items-center gap-3 flex-1 min-w-0">
                      {getStatusIcon(transfer.status, transfer.direction)}
                      <div className="min-w-0 flex-1">
                        <div className="flex items-center gap-2 mb-1">
                          <p className="text-sm font-medium truncate">{transfer.fileName}</p>
                          {getStatusBadge(transfer.status)}
                        </div>
                        <div className="flex items-center gap-4 text-xs text-muted-foreground">
                          <span className="flex items-center gap-1">
                            <Zap className="h-3 w-3" />
                            {formatSpeed(transfer.speed)}
                          </span>
                          <span className="flex items-center gap-1">
                            <Clock className="h-3 w-3" />
                            {formatTime(transfer.eta)}
                          </span>
                          <span>
                            {(transfer.transferredSize / 1024 / 1024).toFixed(1)}MB / {(transfer.totalSize / 1024 / 1024).toFixed(1)}MB
                          </span>
                        </div>
                      </div>
                    </div>
                    
                    <div className="flex items-center gap-1">
                      {transfer.status === 'active' && (
                        <Button
                          variant="ghost"
                          size="sm"
                          onClick={() => onPauseTransfer(transfer.id)}
                          className="h-6 w-6 p-0"
                        >
                          <Pause className="h-3 w-3" />
                        </Button>
                      )}
                      {transfer.status === 'paused' && (
                        <Button
                          variant="ghost"
                          size="sm"
                          onClick={() => onResumeTransfer(transfer.id)}
                          className="h-6 w-6 p-0"
                        >
                          <Play className="h-3 w-3" />
                        </Button>
                      )}
                      {(transfer.status === 'active' || transfer.status === 'paused') && (
                        <Button
                          variant="ghost"
                          size="sm"
                          onClick={() => onCancelTransfer(transfer.id)}
                          className="h-6 w-6 p-0 hover:bg-destructive/10 hover:text-destructive"
                        >
                          <X className="h-3 w-3" />
                        </Button>
                      )}
                    </div>
                  </div>
                  
                  {transfer.status !== 'completed' && transfer.status !== 'failed' && (
                    <div className="space-y-1">
                      <Progress value={progressPercentage} className="h-2" />
                      <div className="flex justify-between text-xs text-muted-foreground">
                        <span>{progressPercentage.toFixed(1)}%</span>
                        <span>
                          {transfer.direction === 'send' ? '上传至' : '下载自'} 设备
                        </span>
                      </div>
                    </div>
                  )}
                </div>
                {index < transfers.length - 1 && <Separator className="mt-4" />}
              </div>
            );
          })}
        </div>
      </CardContent>
    </Card>
  );
};
```

## 测试策略

### 单元测试
- Rust模块功能测试
- TypeScript组件测试
- 加密算法验证测试

### 集成测试
- P2P连接测试
- 文件传输端到端测试
- 跨平台兼容性测试

### 性能测试
- 大文件传输性能
- 多设备并发测试
- 网络质量适应测试

## 部署与分发

### Tauri 2.0 构建配置

#### GitHub Actions 配置
```yaml
# .github/workflows/build.yml
name: Build and Release

on:
  push:
    tags: ['v*']
  workflow_dispatch:

jobs:
  build:
    strategy:
      fail-fast: false
      matrix:
        include:
          - platform: 'macos-latest'
            args: '--target universal-apple-darwin'
          - platform: 'ubuntu-22.04'
            args: ''
          - platform: 'windows-latest'
            args: ''

    runs-on: ${{ matrix.platform }}
    steps:
      - uses: actions/checkout@v4
      
      - name: Setup Rust
        uses: dtolnay/rust-toolchain@stable
        with:
          targets: ${{ matrix.platform == 'macos-latest' && 'aarch64-apple-darwin,x86_64-apple-darwin' || '' }}
      
      - name: Setup Node.js
        uses: actions/setup-node@v4
        with:
          node-version: lts/*
          cache: npm
      
      - name: Install dependencies
        run: npm ci
      
      - name: Install system dependencies (Ubuntu)
        if: matrix.platform == 'ubuntu-22.04'
        run: |
          sudo apt-get update
          sudo apt-get install -y libwebkit2gtk-4.0-dev libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf
      
      - uses: tauri-apps/tauri-action@v0
        env:
          GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}
          APPLE_CERTIFICATE: ${{ secrets.APPLE_CERTIFICATE }}
          APPLE_CERTIFICATE_PASSWORD: ${{ secrets.APPLE_CERTIFICATE_PASSWORD }}
          APPLE_SIGNING_IDENTITY: ${{ secrets.APPLE_SIGNING_IDENTITY }}
          APPLE_ID: ${{ secrets.APPLE_ID }}
          APPLE_PASSWORD: ${{ secrets.APPLE_PASSWORD }}
          APPLE_TEAM_ID: ${{ secrets.APPLE_TEAM_ID }}
          TAURI_PRIVATE_KEY: ${{ secrets.TAURI_PRIVATE_KEY }}
          TAURI_KEY_PASSWORD: ${{ secrets.TAURI_KEY_PASSWORD }}
        with:
          tagName: v__VERSION__
          releaseName: 'P2P File Transfer v__VERSION__'
          releaseBody: 'See the assets to download this version and install.'
          releaseDraft: true
          prerelease: false
          args: ${{ matrix.args }}
```

#### tauri.conf.json 配置
```json
{
  "$schema": "https://schema.tauri.app/config/2.0.0",
  "productName": "P2P File Transfer",
  "version": "1.0.0",
  "identifier": "com.p2p.filetransfer",
  "build": {
    "beforeDevCommand": "npm run dev",
    "devUrl": "http://localhost:1420",
    "beforeBuildCommand": "npm run build",
    "frontendDist": "../dist"
  },
  "app": {
    "windows": [
      {
        "title": "P2P File Transfer",
        "width": 1200,
        "height": 800,
        "minWidth": 800,
        "minHeight": 600,
        "resizable": true,
        "fullscreen": false
      }
    ],
    "security": {
      "csp": "default-src 'self'; style-src 'self' 'unsafe-inline'"
    },
    "trayIcon": {
      "iconPath": "icons/icon.png",
      "iconAsTemplate": true
    }
  },
  "bundle": {
    "active": true,
    "targets": "all",
    "icon": [
      "icons/32x32.png",
      "icons/128x128.png",
      "icons/128x128@2x.png",
      "icons/icon.icns",
      "icons/icon.ico"
    ],
    "publisher": "P2P File Transfer Team",
    "copyright": "Copyright © 2024",
    "category": "Utility",
    "shortDescription": "Fast and secure P2P file transfer",
    "longDescription": "A cross-platform P2P file transfer application built with Tauri 2.0",
    "macOS": {
      "frameworks": [],
      "minimumSystemVersion": "10.15",
      "signingIdentity": null
    },
    "windows": {
      "certificateThumbprint": null,
      "digestAlgorithm": "sha256",
      "timestampUrl": ""
    },
    "linux": {
      "deb": {
        "depends": []
      }
    }
  },
  "plugins": {
    "fs": {
      "scope": ["$DOWNLOAD/*", "$DOCUMENT/*", "$DESKTOP/*"]
    },
    "dialog": {
      "open": true,
      "save": true
    },
    "notification": {
      "all": true
    },
    "shell": {
      "open": true
    }
  }
}
```

### 项目配置文件

#### Vite 配置 (vite.config.ts)
```typescript
import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import path from 'path';

export default defineConfig({
  plugins: [react()],
  resolve: {
    alias: {
      '@': path.resolve(__dirname, './src'),
    },
  },
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: {
      ignored: ['**/src-tauri/**'],
    },
  },
  build: {
    target: 'esnext',
    minify: !process.env.TAURI_DEBUG ? 'esbuild' : false,
    sourcemap: !!process.env.TAURI_DEBUG,
  },
});
```

#### Tailwind 配置 (tailwind.config.js)
```javascript
/** @type {import('tailwindcss').Config} */
module.exports = {
  darkMode: ['class'],
  content: [
    './pages/**/*.{ts,tsx}',
    './components/**/*.{ts,tsx}',
    './app/**/*.{ts,tsx}',
    './src/**/*.{ts,tsx}',
  ],
  prefix: '',
  theme: {
    container: {
      center: true,
      padding: '2rem',
      screens: {
        '2xl': '1400px',
      },
    },
    extend: {
      colors: {
        border: 'hsl(var(--border))',
        input: 'hsl(var(--input))',
        ring: 'hsl(var(--ring))',
        background: 'hsl(var(--background))',
        foreground: 'hsl(var(--foreground))',
        primary: {
          DEFAULT: 'hsl(var(--primary))',
          foreground: 'hsl(var(--primary-foreground))',
        },
        secondary: {
          DEFAULT: 'hsl(var(--secondary))',
          foreground: 'hsl(var(--secondary-foreground))',
        },
        destructive: {
          DEFAULT: 'hsl(var(--destructive))',
          foreground: 'hsl(var(--destructive-foreground))',
        },
        muted: {
          DEFAULT: 'hsl(var(--muted))',
          foreground: 'hsl(var(--muted-foreground))',
        },
        accent: {
          DEFAULT: 'hsl(var(--accent))',
          foreground: 'hsl(var(--accent-foreground))',
        },
        popover: {
          DEFAULT: 'hsl(var(--popover))',
          foreground: 'hsl(var(--popover-foreground))',
        },
        card: {
          DEFAULT: 'hsl(var(--card))',
          foreground: 'hsl(var(--card-foreground))',
        },
      },
      borderRadius: {
        lg: 'var(--radius)',
        md: 'calc(var(--radius) - 2px)',
        sm: 'calc(var(--radius) - 4px)',
      },
      keyframes: {
        'accordion-down': {
          from: { height: '0' },
          to: { height: 'var(--radix-accordion-content-height)' },
        },
        'accordion-up': {
          from: { height: 'var(--radix-accordion-content-height)' },
          to: { height: '0' },
        },
      },
      animation: {
        'accordion-down': 'accordion-down 0.2s ease-out',
        'accordion-up': 'accordion-up 0.2s ease-out',
      },
    },
  },
  plugins: [require('tailwindcss-animate')],
};
```

#### 全局样式 (src/styles/globals.css)
```css
@tailwind base;
@tailwind components;
@tailwind utilities;
 
@layer base {
  :root {
    --background: 0 0% 100%;
    --foreground: 222.2 84% 4.9%;
    --card: 0 0% 100%;
    --card-foreground: 222.2 84% 4.9%;
    --popover: 0 0% 100%;
    --popover-foreground: 222.2 84% 4.9%;
    --primary: 222.2 47.4% 11.2%;
    --primary-foreground: 210 40% 98%;
    --secondary: 210 40% 96%;
    --secondary-foreground: 222.2 47.4% 11.2%;
    --muted: 210 40% 96%;
    --muted-foreground: 215.4 16.3% 46.9%;
    --accent: 210 40% 96%;
    --accent-foreground: 222.2 47.4% 11.2%;
    --destructive: 0 84.2% 60.2%;
    --destructive-foreground: 210 40% 98%;
    --border: 214.3 31.8% 91.4%;
    --input: 214.3 31.8% 91.4%;
    --ring: 222.2 84% 4.9%;
    --radius: 0.5rem;
  }
 
  .dark {
    --background: 222.2 84% 4.9%;
    --foreground: 210 40% 98%;
    --card: 222.2 84% 4.9%;
    --card-foreground: 210 40% 98%;
    --popover: 222.2 84% 4.9%;
    --popover-foreground: 210 40% 98%;
    --primary: 210 40% 98%;
    --primary-foreground: 222.2 47.4% 11.2%;
    --secondary: 217.2 32.6% 17.5%;
    --secondary-foreground: 210 40% 98%;
    --muted: 217.2 32.6% 17.5%;
    --muted-foreground: 215 20.2% 65.1%;
    --accent: 217.2 32.6% 17.5%;
    --accent-foreground: 210 40% 98%;
    --destructive: 0 62.8% 30.6%;
    --destructive-foreground: 210 40% 98%;
    --border: 217.2 32.6% 17.5%;
    --input: 217.2 32.6% 17.5%;
    --ring: 212.7 26.8% 83.9%;
  }
}
 
@layer base {
  * {
    @apply border-border;
  }
  body {
    @apply bg-background text-foreground;
  }
}

/* 自定义样式 */
.file-drop-zone {
  @apply transition-all duration-200 ease-in-out;
}

.file-drop-zone.drag-active {
  @apply border-primary bg-primary/5 scale-[1.02];
}

.transfer-progress {
  @apply transition-all duration-300 ease-out;
}

.device-card:hover {
  @apply shadow-md transform scale-[1.01] transition-all duration-200;
}

/* 滚动条样式 */
.scrollbar-thin {
  scrollbar-width: thin;
  scrollbar-color: hsl(var(--muted-foreground)) transparent;
}

.scrollbar-thin::-webkit-scrollbar {
  width: 6px;
  height: 6px;
}

.scrollbar-thin::-webkit-scrollbar-track {
  background: transparent;
}

.scrollbar-thin::-webkit-scrollbar-thumb {
  background-color: hsl(var(--muted-foreground));
  border-radius: 3px;
}

.scrollbar-thin::-webkit-scrollbar-thumb:hover {
  background-color: hsl(var(--foreground));
}
```

#### TypeScript 配置 (tsconfig.json)
```json
{
  "compilerOptions": {
    "target": "ES2020",
    "useDefineForClassFields": true,
    "lib": ["ES2020", "DOM", "DOM.Iterable"],
    "module": "ESNext",
    "skipLibCheck": true,
    "moduleResolution": "bundler",
    "allowImportingTsExtensions": true,
    "resolveJsonModule": true,
    "isolatedModules": true,
    "noEmit": true,
    "jsx": "react-jsx",
    "strict": true,
    "noUnusedLocals": true,
    "noUnusedParameters": true,
    "noFallthroughCasesInSwitch": true,
    "baseUrl": ".",
    "paths": {
      "@/*": ["./src/*"]
    }
  },
  "include": ["src"],
  "references": [{ "path": "./tsconfig.node.json" }]
}
```

### 快速开始指南

1. **初始化 Tauri 项目**
```bash
npm create tauri-app@latest p2p-file-transfer
cd p2p-file-transfer
```

2. **安装依赖**
```bash
npm install

# 安装 shadcn/ui
npx shadcn-ui@latest init
npx shadcn-ui@latest add button card progress separator avatar badge toast alert-dialog dropdown-menu tabs switch

# 安装其他前端依赖
npm install react-dropzone zustand lucide-react clsx tailwind-merge
```

3. **配置 Tauri 插件**
在 `src-tauri/Cargo.toml` 中添加：
```toml
tauri-plugin-fs = "2.0"
tauri-plugin-dialog = "2.0"
tauri-plugin-notification = "2.0"
tauri-plugin-shell = "2.0"
```

4. **启动开发服务器**
```bash
npm run tauri dev
```

### 分发策略
- **GitHub Releases**: 自动发布多平台安装包
- **官网下载**: 提供直接下载链接
- **包管理器**:
  - **macOS**: Homebrew Cask
  - **Windows**: Chocolatey, Winget
  - **Linux**: AppImage, .deb, .rpm
- **应用商店**: 支持 macOS App Store, Microsoft Store
- **自动更新**: 使用 Tauri Updater 插件

---

## 总结

这个P2P文件传输软件将提供：
1. **简单易用**的跨平台文件传输体验
2. **高效安全**的P2P传输协议
3. **现代化**的用户界面设计
4. **可扩展**的插件架构

通过Tauri框架，我们可以充分利用Rust的性能优势和Web技术的灵活性，创造出一个功能完善、性能优异的P2P文件传输解决方案。
