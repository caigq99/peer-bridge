#![allow(unused_variables, unused_imports, dead_code)]

// IPv6 直连模块 - 利用 IPv6 全球唯一地址特性
use std::net::{Ipv6Addr, SocketAddrV6, TcpListener, TcpStream};
use anyhow::{Result, anyhow};
use serde::{Serialize, Deserialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IPv6PeerInfo {
    pub device_id: String,
    pub ipv6_addresses: Vec<SocketAddrV6>,
    pub preferred_port: u16,
}

pub struct IPv6Direct {
    local_ipv6: Vec<Ipv6Addr>,
}

impl IPv6Direct {
    pub fn new() -> Result<Self> {
        let local_ipv6 = Self::discover_ipv6_addresses()?;
        if local_ipv6.is_empty() {
            return Err(anyhow!("没有可用的 IPv6 地址"));
        }
        Ok(Self { local_ipv6 })
    }

    // 发现本机的所有 IPv6 地址
    fn discover_ipv6_addresses() -> Result<Vec<Ipv6Addr>> {
        use std::process::Command;
        
        let output = if cfg!(target_os = "macos") {
            Command::new("ifconfig")
                .output()?
        } else if cfg!(target_os = "linux") {
            Command::new("ip")
                .args(["addr", "show"])
                .output()?
        } else {
            Command::new("ipconfig")
                .output()?
        };

        let output_str = String::from_utf8_lossy(&output.stdout);
        let mut ipv6_addresses = Vec::new();

        // 解析 IPv6 地址
        for line in output_str.lines() {
            if line.contains("inet6") {
                // 提取 IPv6 地址
                if let Some(addr_str) = line.split_whitespace().nth(1) {
                    // 去掉子网掩码
                    let addr_str = addr_str.split('/').next().unwrap_or(addr_str);
                    if let Ok(addr) = addr_str.parse::<Ipv6Addr>() {
                        // 过滤掉本地链路地址和环回地址
                        if !addr.is_loopback() && !Self::is_link_local(&addr) {
                            ipv6_addresses.push(addr);
                        }
                    }
                }
            }
        }

        Ok(ipv6_addresses)
    }

    // 检查是否是链路本地地址
    fn is_link_local(addr: &Ipv6Addr) -> bool {
        let segments = addr.segments();
        segments[0] == 0xfe80
    }

    // 获取全球单播地址（GUA）
    pub fn get_global_unicast_addresses(&self) -> Vec<Ipv6Addr> {
        self.local_ipv6.iter()
            .filter(|addr| {
                let segments = addr.segments();
                // 全球单播地址通常以 2xxx 或 3xxx 开头
                (segments[0] & 0xe000) == 0x2000
            })
            .cloned()
            .collect()
    }

    // 获取唯一本地地址（ULA）
    pub fn get_unique_local_addresses(&self) -> Vec<Ipv6Addr> {
        self.local_ipv6.iter()
            .filter(|addr| {
                let segments = addr.segments();
                // ULA 地址以 fc00::/7 开头
                (segments[0] & 0xfe00) == 0xfc00
            })
            .cloned()
            .collect()
    }

    // 创建 IPv6 监听器
    pub fn create_listener(&self, port: u16) -> Result<TcpListener> {
        // 监听所有 IPv6 接口
        let addr = SocketAddrV6::new(
            Ipv6Addr::UNSPECIFIED,
            port,
            0,
            0
        );
        
        let listener = TcpListener::bind(addr)?;
        println!("IPv6 监听器启动在: {:?}", listener.local_addr()?);
        
        // 打印所有可连接的地址
        for ipv6 in &self.local_ipv6 {
            println!("可通过以下地址连接: [{}]:{}", ipv6, port);
        }
        
        Ok(listener)
    }

    // 直接连接到 IPv6 地址
    pub fn connect_direct(peer_addr: SocketAddrV6) -> Result<TcpStream> {
        println!("尝试直连 IPv6 地址: {}", peer_addr);
        
        let stream = TcpStream::connect(peer_addr)?;
        println!("✅ IPv6 直连成功！");
        
        Ok(stream)
    }

    // 生成连接信息
    pub fn generate_connection_info(&self, port: u16) -> IPv6PeerInfo {
        let addresses = self.local_ipv6.iter()
            .map(|addr| SocketAddrV6::new(*addr, port, 0, 0))
            .collect();
        
        IPv6PeerInfo {
            device_id: uuid::Uuid::new_v4().to_string(),
            ipv6_addresses: addresses,
            preferred_port: port,
        }
    }
}

// Teredo 隧道支持（Windows 自带的 IPv6 over IPv4 隧道）
pub struct TeredoTunnel;

impl TeredoTunnel {
    // 检查 Teredo 是否可用
    pub fn is_available() -> bool {
        if cfg!(target_os = "windows") {
            // Windows 上检查 Teredo
            if let Ok(output) = std::process::Command::new("netsh")
                .args(["interface", "teredo", "show", "state"])
                .output()
            {
                let output_str = String::from_utf8_lossy(&output.stdout);
                return output_str.contains("qualified");
            }
        }
        false
    }

    // 启用 Teredo（需要管理员权限）
    pub fn enable() -> Result<()> {
        if cfg!(target_os = "windows") {
            std::process::Command::new("netsh")
                .args(["interface", "teredo", "set", "state", "enterpriseclient"])
                .output()?;
            Ok(())
        } else {
            Err(anyhow!("Teredo 仅在 Windows 上可用"))
        }
    }
}

// 6to4 隧道支持（如果有公网 IPv4 地址）
pub struct SixToFourTunnel;

impl SixToFourTunnel {
    // 从公网 IPv4 地址生成 6to4 地址
    pub fn generate_address(ipv4: std::net::Ipv4Addr) -> Option<Ipv6Addr> {
        // 检查是否是公网地址
        if ipv4.is_private() || ipv4.is_loopback() {
            return None;
        }
        
        let octets = ipv4.octets();
        
        // 6to4 地址格式: 2002:wwxx:yyzz::/48
        // 其中 ww.xx.yy.zz 是 IPv4 地址
        Some(Ipv6Addr::new(
            0x2002,
            ((octets[0] as u16) << 8) | (octets[1] as u16),
            ((octets[2] as u16) << 8) | (octets[3] as u16),
            0, 0, 0, 0, 0
        ))
    }
}

// 使用示例
pub async fn demo_ipv6_connection() -> Result<()> {
    // 1. 初始化 IPv6 直连
    let ipv6 = IPv6Direct::new()?;
    
    // 2. 显示可用的 IPv6 地址
    println!("🌐 可用的 IPv6 地址:");
    println!("  全球单播: {:?}", ipv6.get_global_unicast_addresses());
    println!("  唯一本地: {:?}", ipv6.get_unique_local_addresses());
    
    // 3. 创建监听器
    let listener = ipv6.create_listener(8888)?;
    
    // 4. 生成连接信息
    let conn_info = ipv6.generate_connection_info(8888);
    println!("\n📋 连接信息: {}", serde_json::to_string_pretty(&conn_info)?);
    
    // 5. 检查其他隧道方案
    if TeredoTunnel::is_available() {
        println!("✅ Teredo 隧道可用");
    }
    
    println!("\n等待连接或输入对方的 IPv6 地址进行连接...");
    
    Ok(())
}