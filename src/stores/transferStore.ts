import { create } from 'zustand';
import { invoke } from '@tauri-apps/api/core';

export interface FileInfo {
  path: string;
  name: string;
  size: number;
  checksum: string;
  file_type: string;
}

export interface TransferProgress {
  session_id: string;
  file_name: string;
  total_size: number;
  transferred_size: number;
  speed: number; // bytes per second
  eta: number;   // estimated time remaining in seconds
}

export interface TransferSession {
  id: string;
  files: FileInfo[];
  progress: TransferProgress;
  status: 'pending' | 'active' | 'paused' | 'completed' | 'failed';
  direction: 'send' | 'receive';
  targetDeviceId: string;
  createdAt: number;
}

export interface TransferStore {
  // 状态
  selectedFiles: FileInfo[];
  activeSessions: TransferSession[];
  
  // 动作
  selectFiles: () => Promise<void>;
  addFiles: (files: FileInfo[]) => void;
  removeFile: (index: number) => void;
  clearFiles: () => void;
  startTransfer: (targetDeviceId: string) => Promise<string>;
  updateTransferProgress: (sessionId: string, progress: TransferProgress) => void;
  completeTransfer: (sessionId: string) => void;
  failTransfer: (sessionId: string, reason: string) => void;
  refreshTransferSessions: () => Promise<void>;
  monitorTransferProgress: (sessionId: string) => void;
}

export const useTransferStore = create<TransferStore>((set, get) => ({
  // 初始状态
  selectedFiles: [],
  activeSessions: [],
  
  // 选择文件
  selectFiles: async () => {
    try {
      console.log('正在选择文件...');
      
      // 调用文件选择对话框
      const filePaths = await invoke<string[]>('select_files_for_transfer');
      console.log('选择的文件路径:', filePaths);
      
      if (filePaths.length > 0) {
        // 获取文件信息
        const fileInfos = await invoke<FileInfo[]>('get_file_info', { filePaths });
        console.log('文件信息:', fileInfos);
        
        // 添加到已选文件列表
        set((state) => ({
          selectedFiles: [...state.selectedFiles, ...fileInfos]
        }));
      }
      
    } catch (error) {
      console.error('选择文件失败:', error);
      throw error;
    }
  },
  
  // 添加文件
  addFiles: (files: FileInfo[]) => {
    set((state) => ({
      selectedFiles: [...state.selectedFiles, ...files]
    }));
  },
  
  // 移除文件
  removeFile: (index: number) => {
    set((state) => ({
      selectedFiles: state.selectedFiles.filter((_, i) => i !== index)
    }));
  },
  
  // 清空文件列表
  clearFiles: () => {
    set({ selectedFiles: [] });
  },
  
  // 开始传输
  startTransfer: async (targetDeviceId: string) => {
    const { selectedFiles } = get();
    
    if (selectedFiles.length === 0) {
      throw new Error('没有选择要传输的文件');
    }
    
    try {
      console.log('开始文件传输到设备:', targetDeviceId);
      console.log('传输文件:', selectedFiles);
      
      const sessionId = await invoke<string>('send_files_to_device', {
        deviceId: targetDeviceId,
        files: selectedFiles
      });
      
      console.log('传输会话创建成功:', sessionId);
      
      // 创建传输会话记录
      const newSession: TransferSession = {
        id: sessionId,
        files: selectedFiles,
        progress: {
          session_id: sessionId,
          file_name: selectedFiles[0]?.name || '',
          total_size: selectedFiles.reduce((sum, file) => sum + file.size, 0),
          transferred_size: 0,
          speed: 0,
          eta: 0,
        },
        status: 'pending',
        direction: 'send',
        targetDeviceId,
        createdAt: Date.now(),
      };
      
      set((state) => ({
        activeSessions: [...state.activeSessions, newSession],
        selectedFiles: [] // 清空已选文件
      }));
      
      // 开始监控传输进度
      const store = get();
      store.monitorTransferProgress(sessionId);
      
      return sessionId;
      
    } catch (error) {
      console.error('开始传输失败:', error);
      throw error;
    }
  },
  
  // 监控传输进度
  monitorTransferProgress: (sessionId: string) => {
    const checkProgress = async () => {
      try {
        const progress = await invoke<TransferProgress | null>('get_transfer_progress', { sessionId });
        
        if (progress) {
          get().updateTransferProgress(sessionId, progress);
          
          // 如果还在传输中，继续监控
          const session = get().activeSessions.find(s => s.id === sessionId);
          if (session && (session.status === 'active' || session.status === 'pending')) {
            setTimeout(checkProgress, 1000); // 每秒检查一次
          }
        }
      } catch (error) {
        console.error('获取传输进度失败:', error);
        get().failTransfer(sessionId, String(error));
      }
    };
    
    checkProgress();
  },
  
  // 更新传输进度
  updateTransferProgress: (sessionId: string, progress: TransferProgress) => {
    set((state) => ({
      activeSessions: state.activeSessions.map(session => 
        session.id === sessionId 
          ? { 
              ...session, 
              progress, 
              status: progress.transferred_size >= progress.total_size ? 'completed' : 'active'
            }
          : session
      )
    }));
  },
  
  // 完成传输
  completeTransfer: (sessionId: string) => {
    set((state) => ({
      activeSessions: state.activeSessions.map(session =>
        session.id === sessionId
          ? { ...session, status: 'completed' as const }
          : session
      )
    }));
  },
  
  // 传输失败
  failTransfer: (sessionId: string, reason: string) => {
    console.warn('传输失败:', sessionId, reason);
    set((state) => ({
      activeSessions: state.activeSessions.map(session =>
        session.id === sessionId
          ? { ...session, status: 'failed' as const }
          : session
      )
    }));
  },
  
  // 刷新传输会话
  refreshTransferSessions: async () => {
    // 这里可以从后端获取所有传输会话的状态
    // 现在先跳过，因为后端还没有实现这个功能
  },
}));
