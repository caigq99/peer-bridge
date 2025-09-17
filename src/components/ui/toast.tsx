import React, { createContext, useContext, useEffect, useState } from 'react';
import { X, CheckCircle, AlertCircle, AlertTriangle, Info } from 'lucide-react';
import { cn } from '@/lib/utils';

export interface ToastData {
  id: string;
  type: 'success' | 'error' | 'warning' | 'info';
  title: string;
  description?: string;
  duration?: number;
  action?: {
    label: string;
    onClick: () => void;
  };
}

interface ToastContextType {
  toasts: ToastData[];
  addToast: (toast: Omit<ToastData, 'id'>) => void;
  removeToast: (id: string) => void;
  clearAllToasts: () => void;
}

const ToastContext = createContext<ToastContextType | null>(null);

export function useToast() {
  const context = useContext(ToastContext);
  if (!context) {
    throw new Error('useToast must be used within a ToastProvider');
  }
  return context;
}

interface ToastProviderProps {
  children: React.ReactNode;
}

export function ToastProvider({ children }: ToastProviderProps) {
  const [toasts, setToasts] = useState<ToastData[]>([]);

  const addToast = (toast: Omit<ToastData, 'id'>) => {
    const id = Math.random().toString(36).substring(2, 15);
    const newToast = { ...toast, id };
    
    setToasts((prev) => [...prev, newToast]);

    // 自动移除toast
    if (toast.duration !== 0) {
      setTimeout(() => {
        removeToast(id);
      }, toast.duration || 5000);
    }
  };

  const removeToast = (id: string) => {
    setToasts((prev) => prev.filter((toast) => toast.id !== id));
  };

  const clearAllToasts = () => {
    setToasts([]);
  };

  return (
    <ToastContext.Provider value={{ toasts, addToast, removeToast, clearAllToasts }}>
      {children}
      <ToastContainer toasts={toasts} removeToast={removeToast} />
    </ToastContext.Provider>
  );
}

interface ToastContainerProps {
  toasts: ToastData[];
  removeToast: (id: string) => void;
}

function ToastContainer({ toasts, removeToast }: ToastContainerProps) {
  if (toasts.length === 0) return null;

  return (
    <div className="fixed top-4 right-4 z-50 flex flex-col gap-2 w-80 max-w-sm">
      {toasts.map((toast) => (
        <ToastItem key={toast.id} toast={toast} onRemove={removeToast} />
      ))}
    </div>
  );
}

interface ToastItemProps {
  toast: ToastData;
  onRemove: (id: string) => void;
}

function ToastItem({ toast, onRemove }: ToastItemProps) {
  const [isVisible, setIsVisible] = useState(false);
  const [isLeaving, setIsLeaving] = useState(false);

  useEffect(() => {
    // 入场动画
    const timer = setTimeout(() => setIsVisible(true), 50);
    return () => clearTimeout(timer);
  }, []);

  const handleClose = () => {
    setIsLeaving(true);
    setTimeout(() => onRemove(toast.id), 150);
  };

  const getTypeStyles = () => {
    switch (toast.type) {
      case 'success':
        return {
          background: 'bg-green-50 border-green-200',
          icon: <CheckCircle className="h-5 w-5 text-green-600" />,
          title: 'text-green-800',
          description: 'text-green-700'
        };
      case 'error':
        return {
          background: 'bg-red-50 border-red-200',
          icon: <AlertCircle className="h-5 w-5 text-red-600" />,
          title: 'text-red-800',
          description: 'text-red-700'
        };
      case 'warning':
        return {
          background: 'bg-yellow-50 border-yellow-200',
          icon: <AlertTriangle className="h-5 w-5 text-yellow-600" />,
          title: 'text-yellow-800',
          description: 'text-yellow-700'
        };
      default:
        return {
          background: 'bg-blue-50 border-blue-200',
          icon: <Info className="h-5 w-5 text-blue-600" />,
          title: 'text-blue-800',
          description: 'text-blue-700'
        };
    }
  };

  const typeStyles = getTypeStyles();

  return (
    <div
      className={cn(
        'relative rounded-lg border p-4 shadow-lg transition-all duration-200 ease-out',
        typeStyles.background,
        {
          'translate-x-0 opacity-100': isVisible && !isLeaving,
          'translate-x-full opacity-0': !isVisible || isLeaving,
        }
      )}
      style={{
        transform: isVisible && !isLeaving ? 'translateX(0)' : 'translateX(100%)',
      }}
    >
      <div className="flex items-start gap-3">
        <div className="flex-shrink-0">{typeStyles.icon}</div>
        
        <div className="flex-1 min-w-0">
          <div className={cn('text-sm font-medium', typeStyles.title)}>
            {toast.title}
          </div>
          {toast.description && (
            <div className={cn('mt-1 text-sm', typeStyles.description)}>
              {toast.description}
            </div>
          )}
          {toast.action && (
            <div className="mt-3">
              <button
                onClick={toast.action.onClick}
                className={cn(
                  'text-sm font-medium underline hover:no-underline',
                  typeStyles.title
                )}
              >
                {toast.action.label}
              </button>
            </div>
          )}
        </div>

        <button
          onClick={handleClose}
          className={cn(
            'flex-shrink-0 rounded-md p-1 hover:bg-black/5 focus:outline-none focus:ring-2 focus:ring-offset-2',
            toast.type === 'success' && 'focus:ring-green-600',
            toast.type === 'error' && 'focus:ring-red-600',
            toast.type === 'warning' && 'focus:ring-yellow-600',
            toast.type === 'info' && 'focus:ring-blue-600'
          )}
        >
          <X className="h-4 w-4 opacity-60" />
        </button>
      </div>

      {/* 进度条 */}
      {toast.duration && toast.duration > 0 && (
        <div className="absolute bottom-0 left-0 h-1 bg-black/10 rounded-b-lg overflow-hidden">
          <div
            className="h-full bg-current opacity-30 origin-left transform scale-x-0 animate-toast-progress"
            style={{
              animationDuration: `${toast.duration}ms`,
            }}
          />
        </div>
      )}
    </div>
  );
}

// 添加到 globals.css 中
// @keyframes toast-progress {
//   0% { transform: scaleX(0); }
//   100% { transform: scaleX(1); }
// }
