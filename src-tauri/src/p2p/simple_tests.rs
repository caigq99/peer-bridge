#[cfg(test)]
mod tests {
    use crate::p2p::types::*;
    use serde_json;
    use std::net::IpAddr;

    #[test]
    fn test_device_creation() {
        let ip: IpAddr = "192.168.1.100".parse().unwrap();
        let device = Device::new("test_device".to_string(), ip, 8080);
        
        assert_eq!(device.name, "test_device");
        assert_eq!(device.port, 8080);
        assert!(device.is_online());
    }

    #[test]
    fn test_connection_status() {
        let status = ConnectionStatus::Online;
        let json = serde_json::to_string(&status).unwrap();
        assert!(json.contains("Online"));
    }

    #[test]
    fn test_file_info() {
        let file_info = FileInfo {
            path: "/tmp/test.txt".to_string(),
            name: "test.txt".to_string(),
            size: 1024,
            checksum: "abc123".to_string(),
            file_type: "text/plain".to_string(),
        };
        
        assert_eq!(file_info.name, "test.txt");
        assert_eq!(file_info.size, 1024);
    }

    #[test]
    fn test_transfer_progress() {
        let progress = TransferProgress {
            session_id: "session123".to_string(),
            file_name: "test.txt".to_string(),
            total_size: 10000,
            transferred_size: 5000,
            speed: 1000.0,
            eta: 5,
        };
        
        let percentage = (progress.transferred_size as f64 / progress.total_size as f64) * 100.0;
        assert_eq!(percentage, 50.0);
    }

    #[test]
    fn test_transfer_status() {
        let status = TransferStatus::InProgress;
        let json = serde_json::to_string(&status).unwrap();
        assert!(json.contains("InProgress"));
        
        let completed = TransferStatus::Completed;
        let json = serde_json::to_string(&completed).unwrap();
        assert!(json.contains("Completed"));
    }

    #[test]
    fn test_p2p_message_device_announcement() {
        let ip: IpAddr = "192.168.1.100".parse().unwrap();
        let device = Device::new("test_device".to_string(), ip, 8080);
        
        let message = P2PMessage::DeviceAnnouncement {
            device_info: device.clone(),
        };
        
        let json = serde_json::to_string(&message).unwrap();
        let deserialized: P2PMessage = serde_json::from_str(&json).unwrap();
        
        match deserialized {
            P2PMessage::DeviceAnnouncement { device_info } => {
                assert_eq!(device_info.name, "test_device");
            }
            _ => panic!("Wrong message type"),
        }
    }

    #[test]
    fn test_transfer_session() {
        let ip: IpAddr = "192.168.1.100".parse().unwrap();
        let _device = Device::new("test_device".to_string(), ip, 8080);
        
        let progress = TransferProgress {
            session_id: "session123".to_string(),
            file_name: "test.txt".to_string(),
            total_size: 10000,
            transferred_size: 5000,
            speed: 1000.0,
            eta: 5,
        };
        
        let file_info = FileInfo {
            path: "/tmp/test.txt".to_string(),
            name: "test.txt".to_string(),
            size: 10000,
            checksum: "abc123".to_string(),
            file_type: "text/plain".to_string(),
        };
        
        let session = TransferSession {
            id: "session123".to_string(),
            sender_id: "sender123".to_string(),
            receiver_id: "receiver456".to_string(),
            files: vec![file_info],
            status: TransferStatus::InProgress,
            progress,
            created_at: 1000000,
            updated_at: 1000100,
        };
        
        assert_eq!(session.id, "session123");
        assert_eq!(session.files.len(), 1);
        assert!(matches!(session.status, TransferStatus::InProgress));
    }
}