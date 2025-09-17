#[cfg(test)]
mod tests {
    use crate::p2p::types::*;
    use serde_json;

    #[test]
    fn test_device_serialization() {
        let device = Device {
            id: "test_id".to_string(),
            name: "test_device".to_string(),
            ip: "192.168.1.100".to_string(),
            port: 8080,
            status: DeviceStatus::Online,
        };
        
        let json = serde_json::to_string(&device).unwrap();
        let deserialized: Device = serde_json::from_str(&json).unwrap();
        
        assert_eq!(device.id, deserialized.id);
        assert_eq!(device.name, deserialized.name);
    }

    #[test]
    fn test_file_info_creation() {
        let file_info = FileInfo {
            name: "test.txt".to_string(),
            size: 1024,
            path: "/tmp/test.txt".to_string(),
            hash: Some("abc123".to_string()),
        };
        
        assert_eq!(file_info.name, "test.txt");
        assert_eq!(file_info.size, 1024);
    }

    #[test]
    fn test_transfer_progress() {
        let progress = TransferProgress {
            session_id: "session123".to_string(),
            file_name: "test.txt".to_string(),
            file_size: 10000,
            bytes_transferred: 5000,
            transfer_speed: 1000.0,
            eta_seconds: 5,
            is_upload: true,
            status: "active".to_string(),
        };
        
        let percentage = (progress.bytes_transferred as f64 / progress.file_size as f64) * 100.0;
        assert_eq!(percentage, 50.0);
    }

    #[test]
    fn test_network_stats() {
        let stats = NetworkStats {
            bytes_sent: 1000000,
            bytes_received: 2000000,
            average_speed_up: 100.0,
            average_speed_down: 200.0,
            connected_peers: 5,
            active_transfers: 2,
            packet_loss_rate: 0.01,
            average_latency: 50.0,
        };
        
        assert_eq!(stats.connected_peers, 5);
        assert!(stats.packet_loss_rate < 0.05); // Low packet loss
    }

    #[test]
    fn test_error_stats() {
        let error_stats = ErrorStats {
            total_errors: 10,
            network_errors: 3,
            file_errors: 2,
            protocol_errors: 1,
            encryption_errors: 0,
            transfer_errors: 4,
            system_errors: 0,
            recovery_attempts: 5,
            successful_recoveries: 3,
        };
        
        let recovery_rate = error_stats.successful_recoveries as f64 / error_stats.recovery_attempts as f64;
        assert_eq!(recovery_rate, 0.6);
    }

    #[test]
    fn test_transfer_optimization() {
        let optimization = TransferOptimization {
            optimal_chunk_size: 65536,
            recommended_concurrent_transfers: 3,
            suggested_bandwidth_limit: Some(10485760), // 10MB/s
            network_condition: "good".to_string(),
            optimization_tips: vec!["Tip 1".to_string()],
        };
        
        assert_eq!(optimization.optimal_chunk_size, 64 * 1024);
        assert_eq!(optimization.recommended_concurrent_transfers, 3);
    }
}