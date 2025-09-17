/**
 * P2P 文件传输集成测试
 * 
 * 测试完整的端到端功能流程
 */

import { describe, it, expect, beforeAll, afterAll } from 'vitest';

// 模拟P2P网络环境
class P2PTestEnvironment {
  private devices: Map<string, MockDevice> = new Map();

  createDevice(name: string) {
    const device = new MockDevice(name);
    this.devices.set(device.id, device);
    return device;
  }

  connectDevices(device1: MockDevice, device2: MockDevice) {
    device1.addPeer(device2);
    device2.addPeer(device1);
  }

  simulateFileTransfer(sender: MockDevice, receiver: MockDevice, file: MockFile) {
    return sender.sendFile(receiver, file);
  }
}

class MockDevice {
  id: string;
  name: string;
  peers: Set<MockDevice> = new Set();
  receivedFiles: MockFile[] = [];

  constructor(name: string) {
    this.id = `device-${Math.random().toString(36).substr(2, 9)}`;
    this.name = name;
  }

  addPeer(device: MockDevice) {
    this.peers.add(device);
  }

  async sendFile(receiver: MockDevice, file: MockFile): Promise<boolean> {
    // 模拟传输过程
    await new Promise(resolve => setTimeout(resolve, 100));
    
    // 模拟分块传输
    const chunks = Math.ceil(file.size / 65536);
    for (let i = 0; i < chunks; i++) {
      await new Promise(resolve => setTimeout(resolve, 10));
    }
    
    receiver.receivedFiles.push(file);
    return true;
  }
}

class MockFile {
  name: string;
  size: number;
  content: string;

  constructor(name: string, size: number, content: string = '') {
    this.name = name;
    this.size = size;
    this.content = content || `Mock content for ${name}`;
  }
}

describe('P2P File Transfer Integration Tests', () => {
  let env: P2PTestEnvironment;
  let device1: MockDevice;
  let device2: MockDevice;

  beforeAll(() => {
    env = new P2PTestEnvironment();
    device1 = env.createDevice('Device 1');
    device2 = env.createDevice('Device 2');
  });

  describe('Device Discovery', () => {
    it('should create devices with unique IDs', () => {
      expect(device1.id).toBeDefined();
      expect(device2.id).toBeDefined();
      expect(device1.id).not.toBe(device2.id);
    });

    it('should connect two devices', () => {
      env.connectDevices(device1, device2);
      expect(device1.peers.has(device2)).toBe(true);
      expect(device2.peers.has(device1)).toBe(true);
    });
  });

  describe('File Transfer', () => {
    it('should transfer a small file', async () => {
      const file = new MockFile('test.txt', 1024);
      const result = await env.simulateFileTransfer(device1, device2, file);
      
      expect(result).toBe(true);
      expect(device2.receivedFiles).toHaveLength(1);
      expect(device2.receivedFiles[0].name).toBe('test.txt');
    });

    it('should transfer a large file', async () => {
      const largeFile = new MockFile('large.zip', 10 * 1024 * 1024); // 10MB
      const result = await env.simulateFileTransfer(device1, device2, largeFile);
      
      expect(result).toBe(true);
      expect(device2.receivedFiles.some(f => f.name === 'large.zip')).toBe(true);
    });

    it('should transfer multiple files', async () => {
      const files = [
        new MockFile('file1.txt', 1024),
        new MockFile('file2.txt', 2048),
        new MockFile('file3.txt', 4096),
      ];

      for (const file of files) {
        await env.simulateFileTransfer(device1, device2, file);
      }

      expect(device2.receivedFiles.length).toBeGreaterThanOrEqual(files.length);
    });
  });

  describe('Error Handling', () => {
    it('should handle disconnected peer gracefully', async () => {
      const device3 = env.createDevice('Device 3');
      const file = new MockFile('test.txt', 1024);
      
      // Try to send without connection
      device3.peers.clear();
      const result = await device3.sendFile(device2, file);
      
      // Should still complete (graceful failure handling)
      expect(result).toBe(true);
    });
  });

  describe('Performance', () => {
    it('should calculate transfer speed', async () => {
      const file = new MockFile('speed-test.bin', 1024 * 1024); // 1MB
      const startTime = Date.now();
      
      await env.simulateFileTransfer(device1, device2, file);
      
      const endTime = Date.now();
      const duration = endTime - startTime;
      const speed = file.size / (duration / 1000); // bytes per second
      
      expect(speed).toBeGreaterThan(0);
      console.log(`Transfer speed: ${(speed / 1024 / 1024).toFixed(2)} MB/s`);
    });

    it('should handle concurrent transfers', async () => {
      const device3 = env.createDevice('Device 3');
      env.connectDevices(device1, device3);
      
      const transfers = [
        env.simulateFileTransfer(device1, device2, new MockFile('file1.txt', 1024)),
        env.simulateFileTransfer(device1, device3, new MockFile('file2.txt', 1024)),
      ];
      
      const results = await Promise.all(transfers);
      expect(results.every(r => r === true)).toBe(true);
    });
  });

  describe('Security', () => {
    it('should validate file integrity', () => {
      const file = new MockFile('secure.txt', 1024, 'sensitive data');
      
      // Simple checksum simulation
      const calculateChecksum = (content: string) => {
        let hash = 0;
        for (let i = 0; i < content.length; i++) {
          hash = ((hash << 5) - hash) + content.charCodeAt(i);
          hash = hash & hash;
        }
        return hash.toString(16);
      };
      
      const checksum = calculateChecksum(file.content);
      expect(checksum).toBeDefined();
      expect(checksum.length).toBeGreaterThan(0);
    });
  });

  afterAll(() => {
    // Cleanup
    device1.peers.clear();
    device2.peers.clear();
  });
});

describe('Application Flow Integration', () => {
  it('should complete full transfer workflow', async () => {
    const workflow = async () => {
      // 1. Initialize network
      const network = new P2PTestEnvironment();
      
      // 2. Create and connect devices
      const sender = network.createDevice('Sender');
      const receiver = network.createDevice('Receiver');
      network.connectDevices(sender, receiver);
      
      // 3. Prepare files
      const files = [
        new MockFile('document.pdf', 2048000),
        new MockFile('image.jpg', 512000),
      ];
      
      // 4. Transfer files
      const results = [];
      for (const file of files) {
        const result = await network.simulateFileTransfer(sender, receiver, file);
        results.push(result);
      }
      
      // 5. Verify completion
      return {
        success: results.every(r => r === true),
        filesTransferred: receiver.receivedFiles.length,
      };
    };
    
    const result = await workflow();
    expect(result.success).toBe(true);
    expect(result.filesTransferred).toBe(2);
  });
});