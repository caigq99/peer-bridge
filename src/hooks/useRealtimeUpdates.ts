import { useEffect, useRef, useCallback } from 'react';

// 数据更新回调类型定义
export type UpdateCallback = () => Promise<void>;

export interface UpdateSubscription {
  id: string;
  callback: UpdateCallback;
  interval: number; // 更新间隔（毫秒）
  enabled: boolean;
  priority: 'high' | 'medium' | 'low'; // 优先级
}

// 实时数据更新管理器
class RealtimeUpdateManager {
  private subscriptions: Map<string, UpdateSubscription> = new Map();
  private intervals: Map<string, ReturnType<typeof setInterval>> = new Map();
  private isGloballyEnabled: boolean = true;
  private performanceMode: 'high' | 'balanced' | 'power-saving' = 'balanced';

  // 订阅数据更新
  subscribe(subscription: UpdateSubscription): void {
    this.subscriptions.set(subscription.id, subscription);
    
    if (subscription.enabled && this.isGloballyEnabled) {
      this.startSubscription(subscription);
    }
  }

  // 取消订阅
  unsubscribe(id: string): void {
    this.stopSubscription(id);
    this.subscriptions.delete(id);
  }

  // 启用/禁用特定订阅
  setSubscriptionEnabled(id: string, enabled: boolean): void {
    const subscription = this.subscriptions.get(id);
    if (subscription) {
      subscription.enabled = enabled;
      
      if (enabled && this.isGloballyEnabled) {
        this.startSubscription(subscription);
      } else {
        this.stopSubscription(id);
      }
    }
  }

  // 更新订阅间隔
  updateInterval(id: string, interval: number): void {
    const subscription = this.subscriptions.get(id);
    if (subscription) {
      subscription.interval = interval;
      
      // 重启订阅以应用新间隔
      if (subscription.enabled && this.isGloballyEnabled) {
        this.stopSubscription(id);
        this.startSubscription(subscription);
      }
    }
  }

  // 全局启用/禁用
  setGloballyEnabled(enabled: boolean): void {
    this.isGloballyEnabled = enabled;
    
    if (enabled) {
      // 启用所有已启用的订阅
      this.subscriptions.forEach((subscription) => {
        if (subscription.enabled) {
          this.startSubscription(subscription);
        }
      });
    } else {
      // 停止所有订阅
      this.intervals.forEach((_, id) => {
        this.stopSubscription(id);
      });
    }
  }

  // 设置性能模式
  setPerformanceMode(mode: 'high' | 'balanced' | 'power-saving'): void {
    this.performanceMode = mode;
    this.adjustIntervalsForPerformanceMode();
  }

  // 立即触发指定订阅的更新
  async triggerUpdate(id: string): Promise<void> {
    const subscription = this.subscriptions.get(id);
    if (subscription) {
      try {
        await subscription.callback();
      } catch (error) {
        console.error(`更新订阅 ${id} 失败:`, error);
      }
    }
  }

  // 立即触发所有订阅的更新
  async triggerAllUpdates(): Promise<void> {
    const promises = Array.from(this.subscriptions.entries()).map(async ([id, subscription]) => {
      if (subscription.enabled) {
        try {
          await subscription.callback();
        } catch (error) {
          console.error(`更新订阅 ${id} 失败:`, error);
        }
      }
    });

    await Promise.allSettled(promises);
  }

  // 获取订阅状态
  getSubscriptionStatus(): Array<{ id: string; enabled: boolean; interval: number; priority: string }> {
    return Array.from(this.subscriptions.entries()).map(([id, sub]) => ({
      id,
      enabled: sub.enabled,
      interval: sub.interval,
      priority: sub.priority
    }));
  }

  // 启动特定订阅
  private startSubscription(subscription: UpdateSubscription): void {
    if (this.intervals.has(subscription.id)) {
      this.stopSubscription(subscription.id);
    }

    const adjustedInterval = this.getAdjustedInterval(subscription.interval, subscription.priority);
    
    const intervalId = setInterval(async () => {
      try {
        await subscription.callback();
      } catch (error) {
        console.error(`订阅 ${subscription.id} 更新失败:`, error);
      }
    }, adjustedInterval);

    this.intervals.set(subscription.id, intervalId);
  }

  // 停止特定订阅
  private stopSubscription(id: string): void {
    const intervalId = this.intervals.get(id);
    if (intervalId) {
      clearInterval(intervalId);
      this.intervals.delete(id);
    }
  }

  // 根据性能模式调整间隔
  private getAdjustedInterval(baseInterval: number, priority: 'high' | 'medium' | 'low'): number {
    let multiplier = 1;

    switch (this.performanceMode) {
      case 'high':
        multiplier = priority === 'high' ? 0.5 : priority === 'medium' ? 0.8 : 1;
        break;
      case 'balanced':
        multiplier = 1;
        break;
      case 'power-saving':
        multiplier = priority === 'high' ? 1.5 : priority === 'medium' ? 2 : 3;
        break;
    }

    return Math.max(baseInterval * multiplier, 500); // 最小间隔500ms
  }

  // 根据性能模式调整所有间隔
  private adjustIntervalsForPerformanceMode(): void {
    // 重启所有活跃的订阅以应用新的间隔
    const activeSubscriptions = Array.from(this.subscriptions.values()).filter(
      sub => sub.enabled && this.intervals.has(sub.id)
    );

    activeSubscriptions.forEach(subscription => {
      this.stopSubscription(subscription.id);
      this.startSubscription(subscription);
    });
  }

  // 清理所有订阅
  cleanup(): void {
    this.intervals.forEach((intervalId) => {
      clearInterval(intervalId);
    });
    this.intervals.clear();
    this.subscriptions.clear();
  }
}

// 全局实例
const updateManager = new RealtimeUpdateManager();

// React Hook for 实时更新
export function useRealtimeUpdates() {
  const subscriptionsRef = useRef<Set<string>>(new Set());

  // 订阅数据更新
  const subscribe = useCallback((
    id: string,
    callback: UpdateCallback,
    options: {
      interval?: number;
      enabled?: boolean;
      priority?: 'high' | 'medium' | 'low';
    } = {}
  ) => {
    const {
      interval = 2000,
      enabled = true,
      priority = 'medium'
    } = options;

    const subscription: UpdateSubscription = {
      id,
      callback,
      interval,
      enabled,
      priority
    };

    updateManager.subscribe(subscription);
    subscriptionsRef.current.add(id);
  }, []);

  // 取消订阅
  const unsubscribe = useCallback((id: string) => {
    updateManager.unsubscribe(id);
    subscriptionsRef.current.delete(id);
  }, []);

  // 启用/禁用订阅
  const setEnabled = useCallback((id: string, enabled: boolean) => {
    updateManager.setSubscriptionEnabled(id, enabled);
  }, []);

  // 更新间隔
  const updateInterval = useCallback((id: string, interval: number) => {
    updateManager.updateInterval(id, interval);
  }, []);

  // 立即触发更新
  const triggerUpdate = useCallback((id: string) => {
    return updateManager.triggerUpdate(id);
  }, []);

  // 立即触发所有更新
  const triggerAllUpdates = useCallback(() => {
    return updateManager.triggerAllUpdates();
  }, []);

  // 组件卸载时清理订阅
  useEffect(() => {
    return () => {
      subscriptionsRef.current.forEach(id => {
        updateManager.unsubscribe(id);
      });
      subscriptionsRef.current.clear();
    };
  }, []);

  return {
    subscribe,
    unsubscribe,
    setEnabled,
    updateInterval,
    triggerUpdate,
    triggerAllUpdates
  };
}

// 全局管理器控制
export const realtimeManager = {
  setGloballyEnabled: (enabled: boolean) => updateManager.setGloballyEnabled(enabled),
  setPerformanceMode: (mode: 'high' | 'balanced' | 'power-saving') => updateManager.setPerformanceMode(mode),
  getSubscriptionStatus: () => updateManager.getSubscriptionStatus(),
  triggerAllUpdates: () => updateManager.triggerAllUpdates(),
  cleanup: () => updateManager.cleanup()
};

// Hook for 应用级别的数据更新设置
export function useAppUpdatesSettings() {
  const setGlobalEnabled = useCallback((enabled: boolean) => {
    updateManager.setGloballyEnabled(enabled);
  }, []);

  const setPerformanceMode = useCallback((mode: 'high' | 'balanced' | 'power-saving') => {
    updateManager.setPerformanceMode(mode);
  }, []);

  const getStatus = useCallback(() => {
    return updateManager.getSubscriptionStatus();
  }, []);

  return {
    setGlobalEnabled,
    setPerformanceMode,
    getStatus
  };
}
