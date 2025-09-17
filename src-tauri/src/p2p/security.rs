use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Key, Nonce,
};
use anyhow::{Result, anyhow};
use log::{info, debug};
use rand::{RngCore, thread_rng};
use sha2::{Sha256, Digest};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;
use base64;

// 安全配置常量
const AES_KEY_SIZE: usize = 32; // AES-256
const NONCE_SIZE: usize = 12;   // GCM nonce size
const SESSION_KEY_LIFETIME: u64 = 3600; // 1小时
const MAX_ENCRYPTION_CHUNK: usize = 64 * 1024; // 64KB

// 加密密钥类型
#[derive(Debug, Clone)]
pub struct EncryptionKey {
    pub key: Vec<u8>,
    pub created_at: u64,
    pub expires_at: u64,
}

// 会话安全上下文
#[derive(Clone)]
pub struct SecuritySession {
    pub session_id: String,
    pub local_device_id: String,
    pub remote_device_id: String,
    pub encryption_key: EncryptionKey,
    pub cipher: Arc<Mutex<Aes256Gcm>>,
}

impl std::fmt::Debug for SecuritySession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SecuritySession")
            .field("session_id", &self.session_id)
            .field("local_device_id", &self.local_device_id)
            .field("remote_device_id", &self.remote_device_id)
            .field("encryption_key", &self.encryption_key)
            .field("cipher", &"<Aes256Gcm>")
            .finish()
    }
}

// 加密的数据包
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct EncryptedPacket {
    pub nonce: Vec<u8>,
    pub ciphertext: Vec<u8>,
    pub tag: Vec<u8>, // 认证标签
}

// 密钥交换消息
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum KeyExchangeMessage {
    KeyRequest {
        device_id: String,
        public_key_hash: String,
        nonce: Vec<u8>,
    },
    KeyResponse {
        device_id: String,
        encrypted_key: Vec<u8>,
        key_hash: String,
        nonce: Vec<u8>,
    },
    KeyConfirmation {
        device_id: String,
        confirmation_hash: String,
    },
}

// 安全管理器
pub struct SecurityManager {
    device_id: String,
    sessions: Arc<Mutex<HashMap<String, SecuritySession>>>,
    master_key: Vec<u8>,
}

impl SecurityManager {
    pub fn new(device_id: String) -> Self {
        let master_key = Self::generate_master_key();
        
        Self {
            device_id,
            sessions: Arc::new(Mutex::new(HashMap::new())),
            master_key,
        }
    }
    
    // 生成主密钥
    fn generate_master_key() -> Vec<u8> {
        let mut key = vec![0u8; AES_KEY_SIZE];
        thread_rng().fill_bytes(&mut key);
        key
    }
    
    // 为新会话创建安全上下文
    pub async fn create_session(
        &self,
        session_id: String,
        remote_device_id: String,
    ) -> Result<SecuritySession> {
        info!("创建安全会话: {} -> {}", self.device_id, remote_device_id);
        
        // 生成会话密钥
        let session_key = self.derive_session_key(&session_id, &remote_device_id)?;
        let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&session_key.key));
        
        let security_session = SecuritySession {
            session_id: session_id.clone(),
            local_device_id: self.device_id.clone(),
            remote_device_id,
            encryption_key: session_key,
            cipher: Arc::new(Mutex::new(cipher)),
        };
        
        // 存储会话
        {
            let mut sessions = self.sessions.lock().await;
            sessions.insert(session_id, security_session.clone());
        }
        
        info!("安全会话创建完成");
        Ok(security_session)
    }
    
    // 派生会话密钥
    fn derive_session_key(
        &self,
        session_id: &str,
        remote_device_id: &str,
    ) -> Result<EncryptionKey> {
        let mut hasher = Sha256::new();
        hasher.update(&self.master_key);
        hasher.update(session_id.as_bytes());
        hasher.update(remote_device_id.as_bytes());
        hasher.update(self.device_id.as_bytes());
        
        let derived_key = hasher.finalize().to_vec();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        
        Ok(EncryptionKey {
            key: derived_key,
            created_at: now,
            expires_at: now + SESSION_KEY_LIFETIME,
        })
    }
    
    // 加密数据
    pub async fn encrypt_data(
        &self,
        session_id: &str,
        plaintext: &[u8],
    ) -> Result<EncryptedPacket> {
        let session = self.get_session(session_id).await?;
        
        // 检查密钥是否过期
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
            
        if now > session.encryption_key.expires_at {
            return Err(anyhow!("会话密钥已过期"));
        }
        
        // 生成随机 nonce
        let mut nonce_bytes = vec![0u8; NONCE_SIZE];
        thread_rng().fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);
        
        // 加密数据
        let cipher = session.cipher.lock().await;
        let ciphertext = cipher
            .encrypt(nonce, plaintext)
            .map_err(|e| anyhow!("加密失败: {}", e))?;
        
        debug!("数据加密完成，原始大小: {}, 密文大小: {}", 
               plaintext.len(), ciphertext.len());
        
        Ok(EncryptedPacket {
            nonce: nonce_bytes,
            ciphertext,
            tag: vec![], // AES-GCM 的认证标签已包含在 ciphertext 中
        })
    }
    
    // 解密数据
    pub async fn decrypt_data(
        &self,
        session_id: &str,
        encrypted_packet: &EncryptedPacket,
    ) -> Result<Vec<u8>> {
        let session = self.get_session(session_id).await?;
        
        // 验证 nonce 大小
        if encrypted_packet.nonce.len() != NONCE_SIZE {
            return Err(anyhow!("无效的 nonce 大小"));
        }
        
        let nonce = Nonce::from_slice(&encrypted_packet.nonce);
        
        // 解密数据
        let cipher = session.cipher.lock().await;
        let plaintext = cipher
            .decrypt(nonce, encrypted_packet.ciphertext.as_ref())
            .map_err(|e| anyhow!("解密失败: {}", e))?;
        
        debug!("数据解密完成，密文大小: {}, 原始大小: {}", 
               encrypted_packet.ciphertext.len(), plaintext.len());
        
        Ok(plaintext)
    }
    
    // 加密大型数据（分块处理）
    pub async fn encrypt_large_data(
        &self,
        session_id: &str,
        plaintext: &[u8],
    ) -> Result<Vec<EncryptedPacket>> {
        let mut encrypted_chunks = Vec::new();
        
        // 分块加密
        for chunk in plaintext.chunks(MAX_ENCRYPTION_CHUNK) {
            let encrypted_chunk = self.encrypt_data(session_id, chunk).await?;
            encrypted_chunks.push(encrypted_chunk);
        }
        
        info!("大型数据加密完成，总块数: {}", encrypted_chunks.len());
        Ok(encrypted_chunks)
    }
    
    // 解密大型数据
    pub async fn decrypt_large_data(
        &self,
        session_id: &str,
        encrypted_chunks: &[EncryptedPacket],
    ) -> Result<Vec<u8>> {
        let mut plaintext = Vec::new();
        
        // 逐块解密
        for chunk in encrypted_chunks {
            let decrypted_chunk = self.decrypt_data(session_id, chunk).await?;
            plaintext.extend(decrypted_chunk);
        }
        
        info!("大型数据解密完成，总大小: {}", plaintext.len());
        Ok(plaintext)
    }
    
    // 创建密钥交换请求
    pub fn create_key_exchange_request(&self) -> Result<KeyExchangeMessage> {
        let mut nonce = vec![0u8; 16];
        thread_rng().fill_bytes(&mut nonce);
        
        // 计算公钥哈希（这里简化为主密钥的哈希）
        let mut hasher = Sha256::new();
        hasher.update(&self.master_key);
        let public_key_hash = format!("{:x}", hasher.finalize());
        
        Ok(KeyExchangeMessage::KeyRequest {
            device_id: self.device_id.clone(),
            public_key_hash,
            nonce,
        })
    }
    
    // 处理密钥交换请求
    pub async fn handle_key_exchange_request(
        &self,
        request: KeyExchangeMessage,
        session_id: &str,
    ) -> Result<KeyExchangeMessage> {
        match request {
            KeyExchangeMessage::KeyRequest { device_id, public_key_hash: _, nonce: _ } => {
                info!("处理来自 {} 的密钥交换请求", device_id);
                
                // 生成临时会话密钥
                let session_key = self.derive_session_key(session_id, &device_id)?;
                
                // 使用主密钥加密会话密钥（简化实现）
                let encrypted_key = self.encrypt_with_master_key(&session_key.key)?;
                
                // 计算密钥哈希
                let mut hasher = Sha256::new();
                hasher.update(&session_key.key);
                let key_hash = format!("{:x}", hasher.finalize());
                
                let mut response_nonce = vec![0u8; 16];
                thread_rng().fill_bytes(&mut response_nonce);
                
                Ok(KeyExchangeMessage::KeyResponse {
                    device_id: self.device_id.clone(),
                    encrypted_key,
                    key_hash,
                    nonce: response_nonce,
                })
            }
            _ => Err(anyhow!("无效的密钥交换请求")),
        }
    }
    
    // 使用主密钥加密数据
    fn encrypt_with_master_key(&self, data: &[u8]) -> Result<Vec<u8>> {
        let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&self.master_key));
        let mut nonce_bytes = vec![0u8; NONCE_SIZE];
        thread_rng().fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);
        
        let mut ciphertext = cipher
            .encrypt(nonce, data)
            .map_err(|e| anyhow!("主密钥加密失败: {}", e))?;
        
        // 将 nonce 添加到密文前面
        let mut result = nonce_bytes;
        result.append(&mut ciphertext);
        
        Ok(result)
    }
    
    // 使用主密钥解密数据
    fn decrypt_with_master_key(&self, encrypted_data: &[u8]) -> Result<Vec<u8>> {
        if encrypted_data.len() < NONCE_SIZE {
            return Err(anyhow!("加密数据长度不足"));
        }
        
        let (nonce_bytes, ciphertext) = encrypted_data.split_at(NONCE_SIZE);
        let nonce = Nonce::from_slice(nonce_bytes);
        
        let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&self.master_key));
        let plaintext = cipher
            .decrypt(nonce, ciphertext)
            .map_err(|e| anyhow!("主密钥解密失败: {}", e))?;
        
        Ok(plaintext)
    }
    
    // 验证数据完整性
    pub fn verify_data_integrity(&self, data: &[u8], expected_hash: &str) -> Result<bool> {
        let mut hasher = Sha256::new();
        hasher.update(data);
        let actual_hash = format!("{:x}", hasher.finalize());
        
        Ok(actual_hash == expected_hash)
    }
    
    // 计算数据签名（简化版本）
    pub fn sign_data(&self, data: &[u8]) -> Result<String> {
        let mut hasher = Sha256::new();
        hasher.update(&self.master_key);
        hasher.update(data);
        hasher.update(self.device_id.as_bytes());
        
        let signature = format!("{:x}", hasher.finalize());
        Ok(signature)
    }
    
    // 验证数据签名
    pub fn verify_signature(
        &self,
        data: &[u8],
        signature: &str,
        signer_device_id: &str,
    ) -> Result<bool> {
        // 注意：在实际实现中，这里应该使用发送方的公钥
        // 现在使用简化的验证方法
        let mut hasher = Sha256::new();
        hasher.update(&self.master_key);
        hasher.update(data);
        hasher.update(signer_device_id.as_bytes());
        
        let expected_signature = format!("{:x}", hasher.finalize());
        Ok(expected_signature == signature)
    }
    
    // 获取会话
    async fn get_session(&self, session_id: &str) -> Result<SecuritySession> {
        let sessions = self.sessions.lock().await;
        sessions
            .get(session_id)
            .cloned()
            .ok_or_else(|| anyhow!("安全会话不存在: {}", session_id))
    }
    
    // 清理过期会话
    pub async fn cleanup_expired_sessions(&self) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        
        let mut sessions = self.sessions.lock().await;
        let mut expired_sessions = Vec::new();
        
        for (session_id, session) in sessions.iter() {
            if now > session.encryption_key.expires_at {
                expired_sessions.push(session_id.clone());
            }
        }
        
        for session_id in expired_sessions {
            sessions.remove(&session_id);
            info!("清理过期安全会话: {}", session_id);
        }
    }
    
    // 获取会话信息
    pub async fn get_session_info(&self, session_id: &str) -> Result<(u64, u64)> {
        let session = self.get_session(session_id).await?;
        Ok((session.encryption_key.created_at, session.encryption_key.expires_at))
    }
    
    // 刷新会话密钥
    pub async fn refresh_session_key(&self, session_id: &str) -> Result<()> {
        let mut sessions = self.sessions.lock().await;
        
        if let Some(session) = sessions.get_mut(session_id) {
            let new_key = self.derive_session_key(
                session_id,
                &session.remote_device_id,
            )?;
            
            let new_cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&new_key.key));
            
            session.encryption_key = new_key;
            session.cipher = Arc::new(Mutex::new(new_cipher));
            
            info!("会话密钥刷新完成: {}", session_id);
            Ok(())
        } else {
            Err(anyhow!("会话不存在: {}", session_id))
        }
    }
    
    // 导出会话状态（用于调试）
    pub async fn export_session_stats(&self) -> HashMap<String, serde_json::Value> {
        let sessions = self.sessions.lock().await;
        let mut stats = HashMap::new();
        
        for (session_id, session) in sessions.iter() {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs();
            let is_expired = now > session.encryption_key.expires_at;
            
            let session_info = serde_json::json!({
                "local_device": session.local_device_id,
                "remote_device": session.remote_device_id,
                "created_at": session.encryption_key.created_at,
                "expires_at": session.encryption_key.expires_at,
                "is_expired": is_expired
            });
            
            stats.insert(session_id.clone(), session_info);
        }
        
        stats
    }
}

// 安全工具函数
pub mod utils {
    use super::*;
    
    // 生成随机字符串
    pub fn generate_random_string(length: usize) -> String {
        use rand::distributions::{Alphanumeric, DistString};
        Alphanumeric.sample_string(&mut thread_rng(), length)
    }
    
    // 安全比较字符串（防止时序攻击）
    pub fn secure_compare(a: &str, b: &str) -> bool {
        if a.len() != b.len() {
            return false;
        }
        
        let mut result = 0u8;
        for (byte_a, byte_b) in a.bytes().zip(b.bytes()) {
            result |= byte_a ^ byte_b;
        }
        
        result == 0
    }
    
    // 计算数据的 HMAC
    pub fn calculate_hmac(key: &[u8], data: &[u8]) -> Vec<u8> {
        use sha2::Sha256;
        let mut hasher = Sha256::new();
        hasher.update(key);
        hasher.update(data);
        hasher.finalize().to_vec()
    }
    
    // Base64 编码加密数据包
    pub fn encode_encrypted_packet(packet: &EncryptedPacket) -> Result<String> {
        let serialized = serde_json::to_vec(packet)
            .map_err(|e| anyhow!("序列化加密数据包失败: {}", e))?;
        use base64::Engine;
        Ok(base64::engine::general_purpose::STANDARD.encode(serialized))
    }
    
    // Base64 解码加密数据包
    pub fn decode_encrypted_packet(encoded: &str) -> Result<EncryptedPacket> {
        use base64::Engine;
        let decoded = base64::engine::general_purpose::STANDARD.decode(encoded)
            .map_err(|e| anyhow!("Base64解码失败: {}", e))?;
        let packet: EncryptedPacket = serde_json::from_slice(&decoded)
            .map_err(|e| anyhow!("反序列化加密数据包失败: {}", e))?;
        Ok(packet)
    }
}
