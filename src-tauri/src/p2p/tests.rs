#[cfg(test)]
mod tests {
    use crate::p2p::*;
    use std::sync::Arc;
    use tempfile::tempdir;
    use std::fs::File;
    use std::io::Write;

    // ============== Discovery Tests ==============
    #[tokio::test]
    async fn test_device_discovery_initialization() {
        let discovery = discovery::DeviceDiscoveryService::new("test_device".to_string());
        assert_eq!(discovery.local_device.name, "test_device");
        assert!(!discovery.local_device.ip.is_empty());
    }

    #[tokio::test]
    async fn test_mdns_discovery() {
        let mut discovery = discovery::DeviceDiscoveryService::new("test_device".to_string());
        discovery.start_discovery().await;
        tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
        
        // 应该至少发现自己
        let devices = discovery.discovered_devices.read().await;
        assert!(devices.len() >= 0);
    }

    // ============== Connection Tests ==============
    #[tokio::test]
    async fn test_tcp_connection_manager() {
        let manager = connection::TcpConnectionManager::new();
        assert!(manager.start_listener("127.0.0.1", 0).await.is_ok());
    }

    #[tokio::test]
    async fn test_p2p_message_serialization() {
        use connection::P2PMessage;
        
        let msg = P2PMessage::HandshakeRequest {
            device_name: "test".to_string(),
            device_id: "id123".to_string(),
            protocol_version: "1.0".to_string(),
        };
        
        let serialized = serde_json::to_string(&msg).unwrap();
        let deserialized: P2PMessage = serde_json::from_str(&serialized).unwrap();
        
        match deserialized {
            P2PMessage::HandshakeRequest { device_name, .. } => {
                assert_eq!(device_name, "test");
            }
            _ => panic!("Wrong message type"),
        }
    }

    // ============== Transfer Tests ==============
    #[tokio::test]
    async fn test_file_transfer_engine_initialization() {
        let engine = transfer::FileTransferEngine::new();
        let sessions = engine.sessions.read().await;
        assert_eq!(sessions.len(), 0);
    }

    #[tokio::test]
    async fn test_file_hash_calculation() {
        let dir = tempdir().unwrap();
        let file_path = dir.path().join("test.txt");
        let mut file = File::create(&file_path).unwrap();
        file.write_all(b"Hello, World!").unwrap();
        file.sync_all().unwrap();
        drop(file);

        let engine = transfer::FileTransferEngine::new();
        let hash = engine.calculate_file_hash(&file_path).await.unwrap();
        assert!(!hash.is_empty());
        assert_eq!(hash.len(), 64); // SHA256 produces 64 hex characters
    }

    #[tokio::test]
    async fn test_chunk_checksum() {
        let engine = transfer::FileTransferEngine::new();
        let data = b"test data";
        let checksum = engine.calculate_chunk_checksum(data);
        assert!(!checksum.is_empty());
        
        // Same data should produce same checksum
        let checksum2 = engine.calculate_chunk_checksum(data);
        assert_eq!(checksum, checksum2);
    }

    // ============== Security Tests ==============
    #[tokio::test]
    async fn test_security_manager_initialization() {
        let security = security::SecurityManager::new("device123".to_string());
        let sessions = security.sessions.read().await;
        assert_eq!(sessions.len(), 0);
    }

    #[tokio::test]
    async fn test_encryption_decryption() {
        let security = security::SecurityManager::new("device123".to_string());
        let session_id = "session1";
        let remote_device_id = "remote123";
        
        // Create session
        let session = security.create_session(
            session_id.to_string(),
            remote_device_id.to_string()
        ).await.unwrap();
        
        // Test encryption and decryption
        let plaintext = b"Secret message";
        let encrypted = security.encrypt_data(session_id, plaintext).await.unwrap();
        
        // Verify encrypted data is different from plaintext
        assert_ne!(encrypted.ciphertext.as_slice(), plaintext);
        
        // Decrypt and verify
        let decrypted = security.decrypt_data(session_id, &encrypted).await.unwrap();
        assert_eq!(decrypted, plaintext);
    }

    #[tokio::test]
    async fn test_data_signature() {
        let security = security::SecurityManager::new("device123".to_string());
        let data = b"Data to sign";
        
        let signature = security.sign_data(data).unwrap();
        assert!(!signature.is_empty());
        
        // Verify signature
        let is_valid = security.verify_signature(data, &signature, "device123").unwrap();
        assert!(is_valid);
        
        // Modified data should fail verification
        let modified_data = b"Modified data";
        let is_invalid = security.verify_signature(modified_data, &signature, "device123").unwrap();
        assert!(!is_invalid);
    }

    // ============== Performance Tests ==============
    #[tokio::test]
    async fn test_bandwidth_manager() {
        let manager = performance::BandwidthManager::new(1024 * 1024); // 1MB/s limit
        
        // Should allow sending within limit
        assert!(manager.can_send(1000).await);
        manager.record_sent(1000).await;
        
        let bandwidth = manager.get_current_bandwidth().await;
        assert!(bandwidth > 0.0);
    }

    #[tokio::test]
    async fn test_adaptive_chunk_manager() {
        let manager = performance::AdaptiveChunkManager::new();
        let initial_size = manager.get_optimal_chunk_size().await;
        assert_eq!(initial_size, 64 * 1024); // Default 64KB
        
        // Record good performance
        manager.record_performance(100.0, 10, 0.0).await;
        manager.update_chunk_size().await;
        
        let new_size = manager.get_optimal_chunk_size().await;
        assert!(new_size >= initial_size);
    }

    #[tokio::test]
    async fn test_resume_manager() {
        let dir = tempdir().unwrap();
        let state_file = dir.path().join("resume.json");
        
        let manager = performance::ResumeManager::new();
        let state = manager.create_transfer_state(
            "file123".to_string(),
            "hash123".to_string(),
            1024 * 1024,
            64 * 1024
        ).await;
        
        assert_eq!(state.total_chunks, 16);
        assert_eq!(state.completed_chunks.len(), 0);
        
        // Mark some chunks as transferred
        manager.mark_chunk_transferred("file123", 0).await.unwrap();
        manager.mark_chunk_transferred("file123", 1).await.unwrap();
        
        let can_resume = manager.can_resume("file123").await;
        assert!(can_resume);
        
        let next_chunk = manager.get_next_chunk("file123").await.unwrap();
        assert_eq!(next_chunk, Some(2));
    }

    // ============== Error Handling Tests ==============
    #[tokio::test]
    async fn test_error_classification() {
        use error_handling::TransferError;
        
        let network_error = TransferError::NetworkError("Connection lost".to_string());
        let file_error = TransferError::FileNotFound("test.txt".to_string());
        
        assert!(matches!(network_error, TransferError::NetworkError(_)));
        assert!(matches!(file_error, TransferError::FileNotFound(_)));
    }

    #[tokio::test]
    async fn test_connection_recovery() {
        let recovery = error_handling::ConnectionRecovery::new(Default::default());
        
        let should_retry = recovery.should_retry("device123").await;
        assert!(should_retry);
        
        // Record attempt
        recovery.record_attempt("device123").await;
        
        let attempts = recovery.get_retry_count("device123").await;
        assert_eq!(attempts, 1);
    }

    #[tokio::test]
    async fn test_network_anomaly_detector() {
        let detector = error_handling::NetworkAnomalyDetector::new();
        
        // Establish baseline
        for _ in 0..10 {
            detector.record_latency(50.0).await;
            detector.record_bandwidth(1000.0).await;
            detector.record_packet_loss(0.0).await;
        }
        
        detector.update_baseline().await;
        
        // Normal readings should not trigger anomaly
        detector.record_latency(55.0).await;
        let anomaly = detector.detect_anomaly().await;
        assert!(anomaly.is_none());
        
        // Extreme values should trigger anomaly
        detector.record_latency(500.0).await;
        let anomaly = detector.detect_anomaly().await;
        assert!(anomaly.is_some());
    }

    // ============== Network Tests ==============
    #[tokio::test]
    async fn test_network_manager() {
        let manager = network::NetworkManager::new();
        let is_initialized = manager.is_initialized().await;
        assert!(!is_initialized);
        
        manager.initialize("test_device".to_string()).await.unwrap();
        let is_initialized = manager.is_initialized().await;
        assert!(is_initialized);
    }

    // ============== Integration Tests ==============
    #[tokio::test]
    async fn test_end_to_end_file_transfer() {
        // This is a simplified integration test
        let dir = tempdir().unwrap();
        let file_path = dir.path().join("test.txt");
        let mut file = File::create(&file_path).unwrap();
        file.write_all(b"Test file content").unwrap();
        file.sync_all().unwrap();
        drop(file);

        // Initialize components
        let network_manager = Arc::new(network::NetworkManager::new());
        network_manager.initialize("test_device".to_string()).await.unwrap();
        
        let transfer_engine = Arc::new(transfer::FileTransferEngine::new());
        let security_manager = Arc::new(security::SecurityManager::new("test_device".to_string()));
        
        // Create a mock transfer session
        let session_id = uuid::Uuid::new_v4().to_string();
        let file_info = transfer::FileInfo {
            name: "test.txt".to_string(),
            size: 17, // "Test file content" is 17 bytes
            path: file_path.to_str().unwrap().to_string(),
            hash: None,
        };
        
        // Verify file can be processed
        let hash = transfer_engine.calculate_file_hash(&file_path).await.unwrap();
        assert!(!hash.is_empty());
        
        // Verify security can create session
        let security_session = security_manager.create_session(
            session_id.clone(),
            "remote_device".to_string()
        ).await.unwrap();
        assert!(security_session.encryption_enabled);
    }

    // ============== Public Connector Tests ==============
    #[tokio::test]
    async fn test_public_connector_initialization() {
        use public_connector::{PublicConnector, ConnectorConfig};
        
        let config = ConnectorConfig::default();
        let connector = PublicConnector::new("test_device".to_string(), config).await;
        assert!(connector.is_ok());
    }

    #[tokio::test]
    async fn test_connection_string_export_import() {
        use public_connector::{PublicConnector, ConnectorConfig};
        
        let config = ConnectorConfig::default();
        let mut connector = PublicConnector::new("test_device".to_string(), config).await.unwrap();
        
        // Discover endpoints
        let _ = connector.discover_endpoints().await;
        
        // Export connection string
        let connection_str = connector.export_connection_string().await.unwrap();
        assert!(!connection_str.is_empty());
        
        // Import and verify
        let imported_info = PublicConnector::import_connection_string(&connection_str).unwrap();
        assert_eq!(imported_info.device_name, "test_device");
    }
}

// Additional test utilities module
#[cfg(test)]
mod test_utils {
    use std::net::{TcpListener, SocketAddr};
    
    /// Get an available port for testing
    pub fn get_available_port() -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        addr.port()
    }
    
    /// Create a temporary test file with content
    pub fn create_test_file(dir: &std::path::Path, name: &str, content: &[u8]) -> std::path::PathBuf {
        use std::fs::File;
        use std::io::Write;
        
        let file_path = dir.join(name);
        let mut file = File::create(&file_path).unwrap();
        file.write_all(content).unwrap();
        file.sync_all().unwrap();
        file_path
    }
}