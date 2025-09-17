use super::types::{Device};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::mpsc;
use tokio::time::interval;
use log::{info, error, debug};
use std::str::FromStr;
use anyhow::{Result, anyhow};
use mdns_sd::{ServiceDaemon, ServiceInfo};

#[derive(Clone)]
pub struct DeviceDiscoveryService {
    local_device: Device,
    discovered_devices: Arc<Mutex<HashMap<String, Device>>>,
    event_sender: Option<mpsc::UnboundedSender<DiscoveryEvent>>,
    service_name: String,
}

#[derive(Debug, Clone)]
pub enum DiscoveryEvent {
    DeviceFound(Device),
    DeviceUpdated(Device),
    DeviceLost(String),
}

impl DeviceDiscoveryService {
    pub fn new(device_name: String, port: u16) -> Self {
        let local_ip = Self::get_local_ip().unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));
        let local_device = Device::new(device_name, local_ip, port);
        
        Self {
            local_device,
            discovered_devices: Arc::new(Mutex::new(HashMap::new())),
            event_sender: None,
            service_name: "_p2p-file-transfer._tcp.local".to_string(),
        }
    }
    
    pub fn set_event_sender(&mut self, sender: mpsc::UnboundedSender<DiscoveryEvent>) {
        self.event_sender = Some(sender);
    }
    
    pub fn get_local_device(&self) -> &Device {
        &self.local_device
    }
    
    pub fn get_discovered_devices(&self) -> Vec<Device> {
        let devices = self.discovered_devices.lock().unwrap();
        devices.values().cloned().collect()
    }
    
    pub async fn start(&self) -> Result<()> {
        info!("启动设备发现服务 - 设备: {}", self.local_device.name);
        
        // 启动mDNS服务广播
        let broadcast_service = self.clone_for_broadcast();
        tokio::spawn(async move {
            if let Err(e) = broadcast_service.start_mdns_broadcast().await {
                error!("mDNS广播启动失败: {}", e);
            }
        });
        
        // 启动mDNS服务发现
        let discovery_service = self.clone_for_discovery();
        tokio::spawn(async move {
            discovery_service.start_discovery_loop().await;
        });
        
        // 启动定期清理离线设备
        let cleanup_service = self.clone_for_cleanup();
        tokio::spawn(async move {
            cleanup_service.start_cleanup().await;
        });
        
        Ok(())
    }
    
    async fn start_discovery_loop(&self) {
        info!("开始设备发现循环");
        
        let mut interval = interval(Duration::from_secs(15));
        
        loop {
            interval.tick().await;
            
            // 尝试使用 mDNS 发现设备
            if let Err(e) = self.discover_mdns_devices().await {
                debug!("mDNS发现失败，使用模拟发现: {}", e);
                // 如果 mDNS 失败，回退到模拟发现用于开发测试
                self.simulate_device_discovery().await;
            }
        }
    }
    
    async fn discover_mdns_devices(&self) -> Result<()> {
        info!("正在扫描mDNS设备...");
        
        let service_type = "_p2p-file-transfer._tcp.local.";
        let discovery_service = self.clone_for_discovery();
        
        // 使用mdns-sd进行服务发现
        let result = tokio::task::spawn_blocking(move || {
            // 创建mDNS守护进程
            let mdns = ServiceDaemon::new().map_err(|e| anyhow!("创建mDNS服务失败: {}", e))?;
            
            // 浏览服务
            let receiver = mdns.browse(service_type).map_err(|e| anyhow!("浏览服务失败: {}", e))?;
            
            info!("开始浏览mDNS服务: {}", service_type);
            let mut found_devices = 0;
            let timeout = std::time::Instant::now() + Duration::from_secs(5);
            
            // 接收发现事件
            while std::time::Instant::now() < timeout {
                match receiver.recv_timeout(Duration::from_millis(500)) {
                    Ok(event) => {
                        debug!("mDNS事件: {:?}", event);
                        
                        match event {
                            mdns_sd::ServiceEvent::ServiceResolved(info) => {
                                // 解析到设备信息
                                if let Some(device) = discovery_service.parse_service_info(&info) {
                                    // 使用同步方式处理发现的设备
                                    std::thread::spawn({
                    let _discovery_service = discovery_service.clone();
                                        let device = device.clone();
                                        move || {
                                            // 这里需要在同步上下文中处理，暂时只记录
                                            info!("发现设备: {} ({}:{})", device.name, device.ip, device.port);
                                        }
                                    });
                                    found_devices += 1;
                                }
                            }
                            mdns_sd::ServiceEvent::ServiceFound(service_name, service_type) => {
                                debug!("发现服务: {} 类型: {}", service_name, service_type);
                            }
                            mdns_sd::ServiceEvent::ServiceRemoved(service_type, service_name) => {
                                debug!("服务移除: {} 类型: {}", service_name, service_type);
                            }
                            _ => {}
                        }
                    }
                    Err(_) => {
                        // 超时，继续等待
                    }
                }
            }
            
            if found_devices > 0 {
                info!("mDNS发现了 {} 个设备", found_devices);
                Ok(())
            } else {
                debug!("未mDNS发现任何设备，使用模拟发现");
                Err(anyhow!("未发现设备，使用模拟发现"))
            }
        }).await;
        
        match result {
            Ok(discovery_result) => discovery_result,
            Err(e) => {
                error!("mDNS发现任务失败: {}", e);
                Err(anyhow!("mDNS发现任务失败: {}", e))
            }
        }
    }
    
    #[allow(dead_code)]
    async fn process_mdns_response(&self, _response: mdns::Response) {
        // TODO: 实现真正的mDNS响应处理
        debug!("处理mDNS响应功能仍在开发中");
    }
    
    /// 解析mDNS服务信息为设备对象
    fn parse_service_info(&self, service_info: &ServiceInfo) -> Option<Device> {
        debug!("mDNS服务信息: {:?}", service_info);
        
        // 获取设备信息
        let addresses = service_info.get_addresses();
        if addresses.is_empty() {
            debug!("服务信息中没有IP地址");
            return None;
        }
        
        // 从地址列表中获取第一个地址
        let ip_addr = match addresses.iter().next() {
            Some(addr) => *addr, // addresses 已经是 IpAddr 类型
            None => {
                debug!("服务信息中没有IP地址");
                return None;
            }
        };
        let port = service_info.get_port();
        
        // 从属性中获取设备名称和ID
        let properties = service_info.get_properties();
        let device_name = properties.get("name")
            .map(|v| v.val_str().to_string())
            .unwrap_or_else(|| {
                // 如果没有name属性，使用实例名称
                service_info.get_fullname().split('.').next().unwrap_or("未知设备").to_string()
            });
        
        let device_id = properties.get("id")
            .map(|v| v.val_str().to_string())
            .unwrap_or_else(|| {
                // 生成一个临时ID
                format!("{}-{}", device_name, ip_addr)
            });
        
        let mut device = Device::new(device_name, ip_addr, port);
        device.id = device_id;
        
        // 不返回本地设备
        if device.id == self.local_device.id {
            debug!("过滤本地设备: {}", device.id);
            return None;
        }
        
        info!("解析到mDNS设备: {} ({}:{}) ID: {}", 
              device.name, device.ip, device.port, device.id);
        
        Some(device)
    }
    
    async fn simulate_device_discovery(&self) {
        // 模拟发现设备（用于开发测试）
        debug!("使用模拟设备发现");
        
        let simulated_devices = vec![
            Device::new(
                "MacBook Pro (模拟)".to_string(),
                IpAddr::V4(Ipv4Addr::new(192, 168, 1, 100)),
                8080,
            ),
            Device::new(
                "Windows PC (模拟)".to_string(),
                IpAddr::V4(Ipv4Addr::new(192, 168, 1, 101)),
                8080,
            ),
        ];
        
        for device in simulated_devices {
            if device.id != self.local_device.id {
                self.handle_device_discovered(device).await;
            }
        }
    }
    
    async fn handle_device_discovered(&self, device: Device) {
        let mut devices = self.discovered_devices.lock().unwrap();
        
        if let Some(existing_device) = devices.get(&device.id) {
            if existing_device.last_seen < device.last_seen {
                devices.insert(device.id.clone(), device.clone());
                drop(devices);
                
                if let Some(ref sender) = self.event_sender {
                    let _ = sender.send(DiscoveryEvent::DeviceUpdated(device));
                }
            }
        } else {
            info!("发现新设备: {} ({}:{})", device.name, device.ip, device.port);
            devices.insert(device.id.clone(), device.clone());
            drop(devices);
            
            if let Some(ref sender) = self.event_sender {
                let _ = sender.send(DiscoveryEvent::DeviceFound(device));
            }
        }
    }
    
    async fn start_cleanup(&self) {
        let mut interval = interval(Duration::from_secs(30));
        
        loop {
            interval.tick().await;
            self.cleanup_offline_devices().await;
        }
    }
    
    async fn cleanup_offline_devices(&self) {
        let mut devices = self.discovered_devices.lock().unwrap();
        let mut devices_to_remove = Vec::new();
        
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        
        for (device_id, device) in devices.iter() {
            if now - device.last_seen > 60 {
                devices_to_remove.push(device_id.clone());
                info!("设备离线: {} ({}:{})", device.name, device.ip, device.port);
            }
        }
        
        for device_id in &devices_to_remove {
            devices.remove(device_id);
        }
        
        drop(devices);
        
        if let Some(ref sender) = self.event_sender {
            for device_id in devices_to_remove {
                let _ = sender.send(DiscoveryEvent::DeviceLost(device_id));
            }
        }
    }
    
    /// 启动mDNS服务广播，让其他设备能够发现本设备
    async fn start_mdns_broadcast(&self) -> Result<()> {
        info!("启动mDNS服务广播 - 设备: {} ({}:{})", 
              self.local_device.name, self.local_device.ip, self.local_device.port);
        
        let device_name = self.local_device.name.clone();
        let device_ip = self.local_device.ip;
        let device_port = self.local_device.port;
        let device_id = self.local_device.id.clone();
        
        // 使用阻塞任务运行mDNS服务
        let result = tokio::task::spawn_blocking(move || {
            // 创建mDNS服务守护进程
            let mdns = ServiceDaemon::new().map_err(|e| anyhow!("创建mDNS服务失败: {}", e))?;
            
            // 准备服务信息
            let service_type = "_p2p-file-transfer._tcp.local.";
            let instance_name = format!("{}-{}", device_name.replace(" ", "-"), &device_id[..8]);
            
            // 准备TXT记录
            let mut properties = HashMap::new();
            properties.insert("name".to_string(), device_name.clone());
            properties.insert("id".to_string(), device_id.clone());
            properties.insert("version".to_string(), "1.0".to_string());
            properties.insert("proto".to_string(), "tcp".to_string());
            
            // 创建服务信息
            let service_info = ServiceInfo::new(
                service_type,
                &instance_name,
                &format!("{}.local.", instance_name),
                device_ip,
                device_port,
                Some(properties),
            ).map_err(|e| anyhow!("创建服务信息失败: {}", e))?;
            
            // 注册服务
            mdns.register(service_info).map_err(|e| anyhow!("注册服务失败: {}", e))?;
            
            info!("成功注册mDNS服务: {} 在 {}:{}", instance_name, device_ip, device_port);
            
            // 保持服务运行
            loop {
                std::thread::sleep(Duration::from_secs(30));
                debug!("mDNS广播服务运行中...");
            }
        }).await;
        
        match result {
            Ok(service_result) => {
                service_result
            }
            Err(e) => {
                error!("mDNS广播任务失败: {}", e);
                Err(anyhow!("mDNS广播任务失败: {}", e))
            }
        }
    }
    
    
    fn get_local_ip() -> Option<IpAddr> {
        // 获取本机IP地址
        use std::process::Command;
        
        // macOS和Linux上获取本地IP
        if let Ok(output) = Command::new("hostname").arg("-I").output() {
            if let Ok(ip_str) = String::from_utf8(output.stdout) {
                for ip in ip_str.split_whitespace() {
                    if let Ok(parsed_ip) = IpAddr::from_str(ip) {
                        match parsed_ip {
                            IpAddr::V4(v4) => {
                                // 过滤本地回环和链路本地地址
                                if !v4.is_loopback() && !v4.is_link_local() {
                                    return Some(IpAddr::V4(v4));
                                }
                            }
                            IpAddr::V6(v6) => {
                                if !v6.is_loopback() {
                                    return Some(IpAddr::V6(v6));
                                }
                            }
                        }
                    }
                }
            }
        }
        
        // 降级方案：返回默认IP
        Some(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 50)))
    }
    
    fn clone_for_discovery(&self) -> Self {
        Self {
            local_device: self.local_device.clone(),
            discovered_devices: self.discovered_devices.clone(),
            event_sender: self.event_sender.clone(),
            service_name: self.service_name.clone(),
        }
    }
    
    fn clone_for_listen(&self) -> Self {
        Self {
            local_device: self.local_device.clone(),
            discovered_devices: self.discovered_devices.clone(),
            event_sender: self.event_sender.clone(),
            service_name: self.service_name.clone(),
        }
    }
    
    fn clone_for_cleanup(&self) -> Self {
        Self {
            local_device: self.local_device.clone(),
            discovered_devices: self.discovered_devices.clone(),
            event_sender: self.event_sender.clone(),
            service_name: self.service_name.clone(),
        }
    }
    
    fn clone_for_broadcast(&self) -> Self {
        Self {
            local_device: self.local_device.clone(),
            discovered_devices: self.discovered_devices.clone(),
            event_sender: self.event_sender.clone(),
            service_name: self.service_name.clone(),
        }
    }
}
