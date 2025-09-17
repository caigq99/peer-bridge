import { describe, it, expect } from 'vitest';

// Basic test to verify the test setup works
describe('P2P File Transfer App Tests', () => {
  it('should pass basic test', () => {
    expect(true).toBe(true);
  });

  it('should calculate file size correctly', () => {
    const formatFileSize = (bytes: number) => {
      if (bytes === 0) return '0 B';
      const k = 1024;
      const sizes = ['B', 'KB', 'MB', 'GB'];
      const i = Math.floor(Math.log(bytes) / Math.log(k));
      return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i];
    };

    expect(formatFileSize(0)).toBe('0 B');
    expect(formatFileSize(1024)).toBe('1 KB');
    expect(formatFileSize(1048576)).toBe('1 MB');
  });

  it('should validate device status', () => {
    const getStatusFromString = (status: string) => {
      const validStatuses = ['Online', 'Offline', 'Connecting', 'Connected'];
      return validStatuses.includes(status) ? status : 'Offline';
    };

    expect(getStatusFromString('Online')).toBe('Online');
    expect(getStatusFromString('Invalid')).toBe('Offline');
  });
});