import { create } from 'zustand';
import { invoke } from '@tauri-apps/api/core';

export interface Device {
  id: string;
  name: string;
  ip: string;
  port: number;
  status: 'Online' | 'Offline' | 'Connecting' | 'Connected';
  capabilities: string[];
  last_seen: number;
}

export interface DeviceStore {
  // 状态
  localDevice: Device | null;
  discoveredDevices: Device[];
  connectedDevices: Device[];
  isDiscovering: boolean;
  isP2PInitialized: boolean;
  
  // 动作
  initP2PNetwork: (deviceName: string) => Promise<void>;
  refreshDiscoveredDevices: () => Promise<void>;
  connectToDevice: (deviceId: string) => Promise<void>;
  refreshConnectedDevices: () => Promise<void>;
  getLocalDeviceInfo: () => Promise<void>;
  setDiscovering: (isDiscovering: boolean) => void;
  updateDeviceStatus: (deviceId: string, status: Device['status']) => void;
}

export const useDeviceStore = create<DeviceStore>((set, get) => ({
  // 初始状态
  localDevice: null,
  discoveredDevices: [],
  connectedDevices: [],
  isDiscovering: false,
  isP2PInitialized: false,
  
  // 初始化P2P网络
  initP2PNetwork: async (deviceName: string) => {
    try {
      console.log('正在初始化P2P网络...', deviceName);
      const localDeviceId = await invoke<string>('init_p2p_network', { deviceName });
      console.log('P2P网络初始化成功，本地设备ID:', localDeviceId);
      
      set({ isP2PInitialized: true });
      
      // 获取本地设备信息
      await get().getLocalDeviceInfo();
      
      // 开始设备发现
      await get().refreshDiscoveredDevices();
      
    } catch (error) {
      console.error('P2P网络初始化失败:', error);
      throw error;
    }
  },
  
  // 获取本地设备信息
  getLocalDeviceInfo: async () => {
    try {
      const device = await invoke<Device | null>('get_local_device_info');
      if (device) {
        set({ localDevice: device });
      }
    } catch (error) {
      console.error('获取本地设备信息失败:', error);
    }
  },
  
  // 刷新发现的设备
  refreshDiscoveredDevices: async () => {
    if (!get().isP2PInitialized) return;
    
    try {
      set({ isDiscovering: true });
      const devices = await invoke<Device[]>('get_discovered_devices');
      console.log('发现的设备:', devices);
      set({ discoveredDevices: devices });
    } catch (error) {
      console.error('刷新设备列表失败:', error);
    } finally {
      set({ isDiscovering: false });
    }
  },
  
  // 连接到设备
  connectToDevice: async (deviceId: string) => {
    try {
      console.log('正在连接设备:', deviceId);
      
      // 更新设备状态为连接中
      get().updateDeviceStatus(deviceId, 'Connecting');
      
      const success = await invoke<boolean>('connect_to_device', { deviceId });
      
      if (success) {
        console.log('设备连接成功');
        get().updateDeviceStatus(deviceId, 'Connected');
        
        // 刷新已连接设备列表
        await get().refreshConnectedDevices();
      } else {
        console.warn('设备连接失败');
        get().updateDeviceStatus(deviceId, 'Online');
      }
      
    } catch (error) {
      console.error('连接设备失败:', error);
      get().updateDeviceStatus(deviceId, 'Online');
      throw error;
    }
  },
  
  // 刷新已连接的设备
  refreshConnectedDevices: async () => {
    if (!get().isP2PInitialized) return;
    
    try {
      const devices = await invoke<Device[]>('get_connected_devices');
      console.log('已连接的设备:', devices);
      set({ connectedDevices: devices });
    } catch (error) {
      console.error('刷新已连接设备失败:', error);
    }
  },
  
  // 设置发现状态
  setDiscovering: (isDiscovering: boolean) => {
    set({ isDiscovering });
  },
  
  // 更新设备状态
  updateDeviceStatus: (deviceId: string, status: Device['status']) => {
    set((state) => ({
      discoveredDevices: state.discoveredDevices.map(device => 
        device.id === deviceId ? { ...device, status } : device
      )
    }));
  },
}));
