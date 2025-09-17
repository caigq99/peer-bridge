# WARP.md

This file provides guidance to WARP (warp.dev) when working with code in this repository.

## Project Overview

**PeerBridge** is a complete P2P file transfer application built with Tauri 2.0, featuring a Rust backend and React+TypeScript frontend. The project implements secure peer-to-peer file transfers with mDNS device discovery, AES-256 encryption, chunk-based transfers, and a modern UI. The name "PeerBridge" reflects its core mission: bridging the gap between peers for direct, secure file transfers.

## Common Development Commands

### Development
```bash
# Start development server
pnpm run tauri dev
# or 
npm run tauri dev

# Build for production
pnpm run tauri build
# or
npm run tauri build

# Frontend development only
pnpm dev
# or
npm run dev
```

### Testing
```bash
# Run all tests
pnpm test
# or
npm test

# Run tests with UI
pnpm test:ui
# or
npm run test:ui

# Run tests with coverage
pnpm test:coverage
# or 
npm run test:coverage

# End-to-end integration tests
pnpm test e2e/integration.test.ts
```

### Backend Development (Rust)
```bash
# Check Rust code
cd src-tauri && cargo check

# Run Rust tests
cd src-tauri && cargo test

# Build Rust backend only
cd src-tauri && cargo build

# Format Rust code
cd src-tauri && cargo fmt

# Lint Rust code
cd src-tauri && cargo clippy
```

## Architecture Overview

### Backend Architecture (Rust)
- **Entry Point**: `src-tauri/src/lib.rs` - Main Tauri application setup
- **P2P Core**: `src-tauri/src/p2p/` - Complete P2P networking implementation
  - `network.rs` - P2PNetworkManager for overall network coordination  
  - `discovery.rs` - mDNS device discovery service
  - `connection.rs` - TCP connection management and pooling
  - `transfer.rs` - File transfer engine with chunking
  - `security.rs` - AES-256 encryption and key exchange
  - `types.rs` - Core data structures and message protocols
- **Commands**: `src-tauri/src/commands/` - Tauri command handlers for frontend communication
- **Public Connectivity**: Advanced NAT traversal, STUN, and UPnP support in `p2p/public_connector.rs`

### Frontend Architecture (React+TS)
- **Main App**: `src/App.tsx` - Tab-based UI with 7 main sections
- **State Management**: `src/stores/` - Zustand stores for devices, transfers, and app state
- **Components**: Organized by feature with comprehensive UI components using shadcn/ui
- **Real-time Updates**: Smart polling system with priority-based subscriptions

### Key Technical Patterns
- **Async Architecture**: Heavy use of Tokio for async Rust backend operations
- **Message Passing**: Event-driven communication between network components
- **State Synchronization**: Frontend polls backend for real-time updates with intelligent batching
- **Error Recovery**: Comprehensive error handling with automatic retry mechanisms
- **Security Model**: End-to-end AES-256 encryption with secure key exchange

## Development Workflow

### Working with P2P Features
- P2P functionality is centralized in `P2PNetworkManager`
- Device discovery runs automatically via mDNS on local network
- File transfers use chunked protocol with SHA-256 verification
- All network operations are async and use proper error handling

### Adding New Features
1. Define data structures in `src-tauri/src/p2p/types.rs`
2. Implement core logic in appropriate P2P module
3. Add Tauri commands in `src-tauri/src/commands/mod.rs`
4. Update frontend stores and components accordingly
5. Add tests for both Rust and TypeScript code

### Common Debugging
- Use `env_logger` for Rust backend logging
- Frontend logs are available in browser dev tools
- Network issues often relate to mDNS service discovery timing
- Connection issues may require checking TCP port availability

## Configuration

### Development Environment
- Uses pnpm for package management (check package.json scripts)
- Vite for frontend development with Tauri integration
- Tailwind CSS with shadcn/ui components
- Vitest for testing with jsdom environment

### Build Configuration
- Tauri 2.0 configuration in `src-tauri/tauri.conf.json`
- TypeScript strict mode enabled with path aliases (`@/` → `./src/`)
- Rust edition 2021 with comprehensive dependency set for crypto, networking, and P2P

### Key Dependencies
- **Rust**: tauri 2.0, tokio, aes-gcm, sha2, mdns-sd, uuid
- **Frontend**: React 19, TypeScript 5, Radix UI, Zustand, Vite

## Testing Approach

The project includes comprehensive testing infrastructure:
- **Unit Tests**: Rust modules have individual test files
- **Integration Tests**: End-to-end testing in `e2e/integration.test.ts` 
- **Component Tests**: Frontend component testing with React Testing Library
- **Manual Testing**: Built-in testing panel in the UI for real-world scenarios

## Important Technical Notes

- This is a **complete, production-ready application** with all major features implemented
- Uses Tauri 2.0 plugin system for file system, dialog, and notification access
- Implements proper security with AES-256 encryption and secure key exchange
- Supports both local network (mDNS) and public internet (STUN/UPnP) connections
- All file transfers are chunked, verified, and support resume functionality
- Frontend uses modern React patterns with TypeScript strict mode

## Project Status

This project has completed all 6 development phases and is fully functional with:
- Zero TypeScript compilation errors
- Minimal Rust warnings (3, non-functional)
- Complete feature implementation
- Production-ready code quality
- Comprehensive documentation

The application successfully runs and all core P2P file transfer functionality works as intended.