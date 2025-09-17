pub mod discovery;
pub mod connection;
pub mod transfer;
pub mod types;
pub mod network;
pub mod security;
pub mod performance;
pub mod error_handling;
pub mod nat_traversal;
pub mod ipv6_direct;
pub mod port_forward;
pub mod connection_pool;
pub mod public_connector;

#[cfg(test)]
mod simple_tests;
pub use types::*;
pub use network::P2PNetworkManager;
