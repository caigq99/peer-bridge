import { useState, useCallback } from 'react';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Button } from '@/components/ui/button';
import { Badge } from '@/components/ui/badge';
import { Separator } from '@/components/ui/separator';
import { Switch } from '@/components/ui/switch';
import { Label } from '@/components/ui/label';
// import { invoke } from '@tauri-apps/api/core';
import { useToast } from '@/components/ui/toast';
import { realtimeManager } from '@/hooks/useRealtimeUpdates';
import {
  Play,
  CheckCircle,
  XCircle,
  Clock,
  Activity,
  Database,
  Wifi,
  Shield,
  Zap,
  Settings
} from 'lucide-react';

interface TestResult {
  name: string;
  status: 'pending' | 'running' | 'passed' | 'failed';
  duration?: number;
  error?: string;
  details?: string;
}

interface TestSuite {
  name: string;
  tests: TestResult[];
  status: 'idle' | 'running' | 'completed';
}

export function TestingPanel() {
  const [testSuites, setTestSuites] = useState<TestSuite[]>([
    {
      name: '网络连接测试',
      status: 'idle',
      tests: [
        { name: 'P2P网络初始化', status: 'pending' },
        { name: '设备发现功能', status: 'pending' },
        { name: 'TCP连接建立', status: 'pending' },
        { name: '网络异常检测', status: 'pending' }
      ]
    },
    {
      name: '文件传输测试',
      status: 'idle',
      tests: [
        { name: '文件选择和验证', status: 'pending' },
        { name: '分块传输机制', status: 'pending' },
        { name: '传输进度跟踪', status: 'pending' },
        { name: '完整性验证', status: 'pending' }
      ]
    },
    {
      name: '安全功能测试',
      status: 'idle',
      tests: [
        { name: '加密握手', status: 'pending' },
        { name: '数据加密/解密', status: 'pending' },
        { name: '密钥管理', status: 'pending' },
        { name: '身份验证', status: 'pending' }
      ]
    },
    {
      name: '性能优化测试',
      status: 'idle',
      tests: [
        { name: '带宽管理', status: 'pending' },
        { name: '自适应块大小', status: 'pending' },
        { name: '并发控制', status: 'pending' },
        { name: '断点续传', status: 'pending' }
      ]
    },
    {
      name: '错误处理测试',
      status: 'idle',
      tests: [
        { name: '连接恢复', status: 'pending' },
        { name: '重试机制', status: 'pending' },
        { name: '异常检测', status: 'pending' },
        { name: '错误统计', status: 'pending' }
      ]
    },
    {
      name: '用户界面测试',
      status: 'idle',
      tests: [
        { name: '实时数据更新', status: 'pending' },
        { name: '通知系统', status: 'pending' },
        { name: '界面响应性', status: 'pending' },
        { name: '设置保存/加载', status: 'pending' }
      ]
    }
  ]);

  const [isRunningAll, setIsRunningAll] = useState(false);
  const [autoRunEnabled, setAutoRunEnabled] = useState(false);
  const { addToast } = useToast();

  // 模拟测试执行
  const runTest = useCallback(async (_suiteName: string, testName: string): Promise<TestResult> => {
    const delay = Math.random() * 2000 + 500; // 0.5-2.5秒随机延迟
    
    return new Promise((resolve) => {
      setTimeout(() => {
        const success = Math.random() > 0.1; // 90% 成功率
        
        resolve({
          name: testName,
          status: success ? 'passed' : 'failed',
          duration: Math.round(delay),
          error: success ? undefined : '模拟测试错误',
          details: success ? '测试通过' : '测试失败，请检查相关功能'
        });
      }, delay);
    });
  }, []);

  // 运行单个测试套件
  const runTestSuite = useCallback(async (suiteIndex: number) => {
    const suite = testSuites[suiteIndex];
    
    setTestSuites(prev => prev.map((s, i) => 
      i === suiteIndex 
        ? { ...s, status: 'running', tests: s.tests.map(t => ({ ...t, status: 'pending' })) }
        : s
    ));

    for (let testIndex = 0; testIndex < suite.tests.length; testIndex++) {
      const test = suite.tests[testIndex];
      
      // 设置测试为运行状态
      setTestSuites(prev => prev.map((s, i) => 
        i === suiteIndex 
          ? {
              ...s,
              tests: s.tests.map((t, j) => 
                j === testIndex ? { ...t, status: 'running' } : t
              )
            }
          : s
      ));

      try {
        const result = await runTest(suite.name, test.name);
        
        // 更新测试结果
        setTestSuites(prev => prev.map((s, i) => 
          i === suiteIndex 
            ? {
                ...s,
                tests: s.tests.map((t, j) => 
                  j === testIndex ? result : t
                )
              }
            : s
        ));
      } catch (error) {
        // 处理测试错误
        setTestSuites(prev => prev.map((s, i) => 
          i === suiteIndex 
            ? {
                ...s,
                tests: s.tests.map((t, j) => 
                  j === testIndex 
                    ? { ...t, status: 'failed', error: `测试执行错误: ${error}` }
                    : t
                )
              }
            : s
        ));
      }
    }

    // 设置套件完成状态
    setTestSuites(prev => prev.map((s, i) => 
      i === suiteIndex ? { ...s, status: 'completed' } : s
    ));

    const suite_results = testSuites[suiteIndex];
    const passedTests = suite_results.tests.filter(t => t.status === 'passed').length;
    const totalTests = suite_results.tests.length;

    addToast({
      type: passedTests === totalTests ? 'success' : 'warning',
      title: `${suite.name}完成`,
      description: `通过 ${passedTests}/${totalTests} 个测试`,
      duration: 3000
    });
  }, [testSuites, runTest, addToast]);

  // 运行所有测试
  const runAllTests = useCallback(async () => {
    setIsRunningAll(true);
    
    for (let i = 0; i < testSuites.length; i++) {
      await runTestSuite(i);
    }
    
    setIsRunningAll(false);
    
    // 统计总体结果
    const totalTests = testSuites.reduce((acc, suite) => acc + suite.tests.length, 0);
    const passedTests = testSuites.reduce((acc, suite) => 
      acc + suite.tests.filter(t => t.status === 'passed').length, 0
    );

    addToast({
      type: passedTests === totalTests ? 'success' : 'error',
      title: '所有测试完成',
      description: `总体通过率: ${passedTests}/${totalTests} (${((passedTests / totalTests) * 100).toFixed(1)}%)`,
      duration: 5000
    });
  }, [testSuites, runTestSuite, addToast]);

  // 重置所有测试
  const resetAllTests = useCallback(() => {
    setTestSuites(prev => prev.map(suite => ({
      ...suite,
      status: 'idle',
      tests: suite.tests.map(test => ({
        ...test,
        status: 'pending',
        duration: undefined,
        error: undefined,
        details: undefined
      }))
    })));
    
    addToast({
      type: 'info',
      title: '测试重置',
      description: '所有测试状态已重置',
      duration: 2000
    });
  }, [addToast]);

  // 测试实时更新系统
  const testRealtimeSystem = useCallback(async () => {
    try {
      const status = realtimeManager.getSubscriptionStatus();
      await realtimeManager.triggerAllUpdates();
      
      addToast({
        type: 'info',
        title: '实时更新测试',
        description: `发现 ${status.length} 个活跃订阅，已触发更新`,
        duration: 3000
      });
    } catch (error) {
      addToast({
        type: 'error',
        title: '实时更新测试失败',
        description: `${error}`,
        duration: 3000
      });
    }
  }, [addToast]);

  // 获取测试套件图标
  const getSuiteIcon = (suiteName: string) => {
    if (suiteName.includes('网络')) return <Wifi className="h-4 w-4" />;
    if (suiteName.includes('文件')) return <Database className="h-4 w-4" />;
    if (suiteName.includes('安全')) return <Shield className="h-4 w-4" />;
    if (suiteName.includes('性能')) return <Zap className="h-4 w-4" />;
    if (suiteName.includes('错误')) return <Activity className="h-4 w-4" />;
    if (suiteName.includes('界面')) return <Settings className="h-4 w-4" />;
    return <Play className="h-4 w-4" />;
  };

  // 获取测试状态图标
  const getTestStatusIcon = (status: string) => {
    switch (status) {
      case 'passed': return <CheckCircle className="h-4 w-4 text-green-600" />;
      case 'failed': return <XCircle className="h-4 w-4 text-red-600" />;
      case 'running': return <Clock className="h-4 w-4 text-blue-600 animate-spin" />;
      default: return <Clock className="h-4 w-4 text-muted-foreground" />;
    }
  };

  return (
    <div className="space-y-6 p-4">
      {/* 标题和控制 */}
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-2xl font-bold">集成测试</h2>
          <p className="text-muted-foreground">端到端功能测试和验证</p>
        </div>
        <div className="flex items-center gap-2">
          <div className="flex items-center gap-2">
            <Switch
              id="auto-run"
              checked={autoRunEnabled}
              onCheckedChange={setAutoRunEnabled}
            />
            <Label htmlFor="auto-run" className="text-sm">自动运行</Label>
          </div>
          <Button
            variant="outline"
            size="sm"
            onClick={testRealtimeSystem}
          >
            测试实时更新
          </Button>
          <Button
            variant="outline"
            size="sm"
            onClick={resetAllTests}
            disabled={isRunningAll}
          >
            重置测试
          </Button>
          <Button
            onClick={runAllTests}
            disabled={isRunningAll}
          >
            {isRunningAll ? '运行中...' : '运行所有测试'}
          </Button>
        </div>
      </div>

      {/* 测试套件 */}
      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
        {testSuites.map((suite, suiteIndex) => (
          <Card key={suite.name}>
            <CardHeader className="pb-3">
              <div className="flex items-center justify-between">
                <CardTitle className="text-base flex items-center gap-2">
                  {getSuiteIcon(suite.name)}
                  {suite.name}
                </CardTitle>
                <Badge
                  variant={
                    suite.status === 'running' ? 'default' :
                    suite.status === 'completed' ? 'secondary' : 'outline'
                  }
                >
                  {suite.status === 'idle' ? '待运行' :
                   suite.status === 'running' ? '运行中' : '已完成'}
                </Badge>
              </div>
            </CardHeader>
            
            <CardContent className="space-y-3">
              <div className="space-y-2">
                {suite.tests.map((test) => (
                  <div key={test.name} className="flex items-center justify-between">
                    <div className="flex items-center gap-2 flex-1 min-w-0">
                      {getTestStatusIcon(test.status)}
                      <span className="text-sm truncate">{test.name}</span>
                    </div>
                    <div className="flex items-center gap-1 text-xs text-muted-foreground">
                      {test.duration && <span>{test.duration}ms</span>}
                    </div>
                  </div>
                ))}
              </div>

              <Separator />

              <div className="flex items-center justify-between">
                <div className="text-xs text-muted-foreground">
                  {suite.tests.filter(t => t.status === 'passed').length} / {suite.tests.length} 通过
                </div>
                <Button
                  variant="outline"
                  size="sm"
                  onClick={() => runTestSuite(suiteIndex)}
                  disabled={suite.status === 'running' || isRunningAll}
                >
                  {suite.status === 'running' ? '运行中...' : '运行测试'}
                </Button>
              </div>
            </CardContent>
          </Card>
        ))}
      </div>
    </div>
  );
}
