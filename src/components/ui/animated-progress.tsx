import { useEffect, useState } from 'react';
import { cn } from '@/lib/utils';

interface AnimatedProgressProps {
  value: number;
  className?: string;
  showValue?: boolean;
  animationDuration?: number;
  color?: 'default' | 'success' | 'warning' | 'error';
  size?: 'sm' | 'md' | 'lg';
  striped?: boolean;
  pulsing?: boolean;
}

export function AnimatedProgress({
  value,
  className,
  showValue = false,
  animationDuration = 300,
  color = 'default',
  size = 'md',
  striped = false,
  pulsing = false
}: AnimatedProgressProps) {
  const [animatedValue, setAnimatedValue] = useState(0);

  useEffect(() => {
    const timer = setTimeout(() => {
      setAnimatedValue(value);
    }, 50);

    return () => clearTimeout(timer);
  }, [value]);

  const getColorClasses = () => {
    switch (color) {
      case 'success':
        return 'bg-green-500';
      case 'warning':
        return 'bg-yellow-500';
      case 'error':
        return 'bg-red-500';
      default:
        return 'bg-primary';
    }
  };

  const getSizeClasses = () => {
    switch (size) {
      case 'sm':
        return 'h-1';
      case 'lg':
        return 'h-4';
      default:
        return 'h-2';
    }
  };

  return (
    <div className={cn('relative w-full', className)}>
      <div
        className={cn(
          'w-full overflow-hidden rounded-full bg-secondary',
          getSizeClasses()
        )}
      >
        <div
          className={cn(
            'h-full rounded-full transition-all duration-300 ease-out',
            getColorClasses(),
            {
              'bg-gradient-to-r from-transparent to-white/30 bg-[length:2rem_100%] animate-pulse':
                striped,
              'animate-pulse': pulsing && !striped,
            }
          )}
          style={{
            width: `${Math.min(Math.max(animatedValue, 0), 100)}%`,
            transition: `width ${animationDuration}ms cubic-bezier(0.4, 0, 0.2, 1)`,
          }}
        />
      </div>
      {showValue && (
        <div className="absolute inset-0 flex items-center justify-center">
          <span
            className={cn(
              'text-xs font-medium',
              size === 'sm' ? 'text-[10px]' : 'text-xs',
              animatedValue > 50 ? 'text-white' : 'text-foreground'
            )}
          >
            {Math.round(animatedValue)}%
          </span>
        </div>
      )}
    </div>
  );
}
