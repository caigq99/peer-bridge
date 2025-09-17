import React from 'react';
import { Loader2 } from 'lucide-react';
import { cn } from '@/lib/utils';

interface LoadingSpinnerProps {
  size?: 'sm' | 'md' | 'lg' | 'xl';
  className?: string;
  color?: 'default' | 'primary' | 'secondary' | 'muted';
}

export function LoadingSpinner({ 
  size = 'md', 
  className,
  color = 'default' 
}: LoadingSpinnerProps) {
  const getSizeClass = () => {
    switch (size) {
      case 'sm': return 'h-4 w-4';
      case 'lg': return 'h-8 w-8';
      case 'xl': return 'h-12 w-12';
      default: return 'h-6 w-6';
    }
  };

  const getColorClass = () => {
    switch (color) {
      case 'primary': return 'text-primary';
      case 'secondary': return 'text-secondary';
      case 'muted': return 'text-muted-foreground';
      default: return 'text-current';
    }
  };

  return (
    <Loader2 
      className={cn(
        'animate-spin',
        getSizeClass(),
        getColorClass(),
        className
      )} 
    />
  );
}

interface LoadingDotsProps {
  className?: string;
  color?: 'default' | 'primary' | 'secondary' | 'muted';
}

export function LoadingDots({ className, color = 'default' }: LoadingDotsProps) {
  const getColorClass = () => {
    switch (color) {
      case 'primary': return 'bg-primary';
      case 'secondary': return 'bg-secondary';
      case 'muted': return 'bg-muted-foreground';
      default: return 'bg-current';
    }
  };

  return (
    <div className={cn('flex space-x-1', className)}>
      {[0, 1, 2].map((i) => (
        <div
          key={i}
          className={cn(
            'h-2 w-2 rounded-full animate-bounce',
            getColorClass()
          )}
          style={{
            animationDelay: `${i * 0.1}s`,
            animationDuration: '0.6s',
          }}
        />
      ))}
    </div>
  );
}

interface LoadingBarProps {
  className?: string;
  color?: 'default' | 'primary' | 'secondary' | 'muted';
}

export function LoadingBar({ className, color = 'default' }: LoadingBarProps) {
  const getColorClass = () => {
    switch (color) {
      case 'primary': return 'bg-primary';
      case 'secondary': return 'bg-secondary';
      case 'muted': return 'bg-muted-foreground';
      default: return 'bg-current';
    }
  };

  return (
    <div className={cn('w-full h-1 bg-muted rounded-full overflow-hidden', className)}>
      <div
        className={cn(
          'h-full rounded-full animate-loading-bar',
          getColorClass()
        )}
      />
    </div>
  );
}

interface LoadingSkeletonProps {
  className?: string;
  lines?: number;
  avatar?: boolean;
}

export function LoadingSkeleton({ 
  className, 
  lines = 3, 
  avatar = false 
}: LoadingSkeletonProps) {
  return (
    <div className={cn('animate-pulse', className)}>
      {avatar && (
        <div className="flex items-center space-x-4 mb-4">
          <div className="h-12 w-12 bg-muted rounded-full"></div>
          <div className="space-y-2 flex-1">
            <div className="h-4 bg-muted rounded w-1/4"></div>
            <div className="h-3 bg-muted rounded w-1/2"></div>
          </div>
        </div>
      )}
      <div className="space-y-3">
        {Array.from({ length: lines }).map((_, i) => (
          <div
            key={i}
            className="h-3 bg-muted rounded"
            style={{
              width: `${Math.random() * 40 + 60}%`,
            }}
          ></div>
        ))}
      </div>
    </div>
  );
}

interface LoadingOverlayProps {
  visible: boolean;
  children?: React.ReactNode;
  className?: string;
  spinnerSize?: 'sm' | 'md' | 'lg' | 'xl';
  message?: string;
}

export function LoadingOverlay({
  visible,
  children,
  className,
  spinnerSize = 'lg',
  message
}: LoadingOverlayProps) {
  if (!visible) return null;

  return (
    <div
      className={cn(
        'absolute inset-0 bg-background/80 backdrop-blur-sm z-50',
        'flex flex-col items-center justify-center',
        className
      )}
    >
      <LoadingSpinner size={spinnerSize} />
      {message && (
        <p className="mt-4 text-sm text-muted-foreground text-center">
          {message}
        </p>
      )}
      {children}
    </div>
  );
}

interface LoadingStateProps {
  loading: boolean;
  error?: string;
  empty?: boolean;
  emptyMessage?: string;
  errorMessage?: string;
  children: React.ReactNode;
  className?: string;
  skeletonLines?: number;
  onRetry?: () => void;
}

export function LoadingState({
  loading,
  error,
  empty,
  emptyMessage = '暂无数据',
  errorMessage = '加载失败',
  children,
  className,
  skeletonLines = 3,
  onRetry
}: LoadingStateProps) {
  if (loading) {
    return (
      <div className={cn('p-4', className)}>
        <LoadingSkeleton lines={skeletonLines} />
      </div>
    );
  }

  if (error) {
    return (
      <div className={cn('p-4 text-center', className)}>
        <div className="text-destructive mb-2">{errorMessage}</div>
        <div className="text-sm text-muted-foreground mb-4">{error}</div>
        {onRetry && (
          <button
            onClick={onRetry}
            className="px-4 py-2 bg-primary text-primary-foreground rounded-md text-sm hover:bg-primary/90"
          >
            重试
          </button>
        )}
      </div>
    );
  }

  if (empty) {
    return (
      <div className={cn('p-4 text-center text-muted-foreground', className)}>
        {emptyMessage}
      </div>
    );
  }

  return <>{children}</>;
}
