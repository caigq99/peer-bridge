# PeerBridge 🌉

> **Bridge Your Files, Peer to Peer**  
> 安全、快速、直连的点对点文件传输桥梁

[![Built with Tauri](https://img.shields.io/badge/Built%20with-Tauri%202.0-24C8DB?logo=tauri)](https://tauri.app)
[![Rust](https://img.shields.io/badge/Rust-1.70%2B-000000?logo=rust)](https://rust-lang.org)
[![React](https://img.shields.io/badge/React-18-61DAFB?logo=react)](https://react.dev)
[![TypeScript](https://img.shields.io/badge/TypeScript-5.0-3178C6?logo=typescript)](https://www.typescriptlang.org)

## ✨ 特性

### 🔐 **安全可靠**
- AES-256 端到端加密
- SHA-256 文件完整性验证
- 无需通过任何中转服务器

### ⚡ **极速传输**
- 智能分块传输，充分利用带宽
- 支持断点续传
- 并发传输多个文件

### 🌐 **跨网直连**
- 局域网自动发现（mDNS）
- 支持公网直连（NAT穿透）
- 无需配置，开箱即用

### 🎨 **现代界面**
- 简洁优雅的用户界面
- 实时传输进度显示
- 深色/浅色主题支持

## 🚀 快速开始

### 开发环境

```bash
# 克隆项目
git clone https://github.com/yourusername/peerbridge.git
cd peerbridge

# 安装依赖
pnpm install

# 启动开发服务器
pnpm run tauri dev
```

### 构建发布版

```bash
# 构建应用
pnpm run tauri build
```

## 📦 下载安装

即将发布，敬请期待...

<!-- 
### 下载最新版本
- [macOS](https://github.com/yourusername/peerbridge/releases/latest/download/PeerBridge.dmg)
- [Windows](https://github.com/yourusername/peerbridge/releases/latest/download/PeerBridge.msi)
- [Linux](https://github.com/yourusername/peerbridge/releases/latest/download/PeerBridge.AppImage)
-->

## 🎯 使用场景

- **团队协作**：在办公室内快速分享大文件
- **家庭共享**：家庭成员之间传输照片和视频
- **临时传输**：无需登录账号，即连即传
- **隐私保护**：敏感文件不经过任何第三方服务器

## 🛠️ 技术架构

- **后端**：Rust + Tauri 2.0 + Tokio
- **前端**：React 18 + TypeScript + Tailwind CSS
- **网络**：mDNS + TCP/IP + STUN/UPnP
- **安全**：AES-256-GCM + SHA-256

## 📄 许可证

MIT License

## 🤝 贡献

欢迎提交 Issue 和 Pull Request！

## 📧 联系我们

- GitHub: [PeerBridge](https://github.com/yourusername/peerbridge)
- Email: contact@peerbridge.app

---

**PeerBridge** - 让文件传输回归简单 🌉
