import '@testing-library/jest-dom';

// Mock Tauri API
(globalThis as any).__TAURI__ = {
  invoke: async () => {
    return Promise.resolve();
  },
};

// Mock window.matchMedia
Object.defineProperty(window, 'matchMedia', {
  writable: true,
  value: (query: string) => ({
    matches: false,
    media: query,
    onchange: null,
    addListener: () => {},
    removeListener: () => {},
    addEventListener: () => {},
    removeEventListener: () => {},
    dispatchEvent: () => false,
  }),
});