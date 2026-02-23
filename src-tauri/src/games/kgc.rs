use super::{GameEngine, GameId, GameProfile};
use std::collections::HashMap;

pub struct KGCProfile;

impl KGCProfile {
    pub fn new() -> Self {
        Self
    }
}

impl GameProfile for KGCProfile {
    fn id(&self) -> GameId {
        GameId::KGC
    }

    fn name(&self) -> String {
        "King God Castle".to_string()
    }

    fn package_id(&self) -> Option<String> {
        Some("com.awesomepiece.castle".to_string())
    }

    fn game_engine(&self) -> GameEngine {
        GameEngine::Unity
    }

    fn is_builtin(&self) -> bool {
        true
    }

    fn get_aes_key(&self) -> Result<String, String> {
        // Built-in KGC AES key (public/known value)
        Ok("cnf1tl65djs2wp3g".to_string())
    }

    fn get_api_headers(&self) -> HashMap<String, String> {
        let mut headers = HashMap::new();

        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let time_hash = format!("{:x}", timestamp);

        headers.insert("Content-Type".to_string(), "application/json".to_string());
        headers.insert("Accept".to_string(), "*/*".to_string());
        headers.insert("Accept-Language".to_string(), "vi-VN,vi;q=0.9".to_string());
        headers.insert("Accept-Encoding".to_string(), "gzip, deflate, br".to_string());
        headers.insert("x-unity-version".to_string(), "2022.3.62f3".to_string());
        headers.insert("version".to_string(), "165.0.00".to_string());
        headers.insert("time".to_string(), time_hash);
        headers.insert("encryptedwithhex".to_string(), "true".to_string());

        headers
    }

    fn get_default_api_body(&self) -> serde_json::Value {
        serde_json::json!({
            "platform": "IOS",
            "version": "165.0.00"
        })
    }

    fn get_cdn_regex(&self) -> String {
        // Regex to match: https://kgc-cdn-1.awesomepiece.com/patch/LIVE/<DATE>/<PLATFORM>/<PLATFORM_2>
        r"https://kgc-cdn-1\.awesomepiece\.com/patch/LIVE/[^/]+/[^/]+/[^/]+".to_string()
    }
}
