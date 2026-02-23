use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::AppHandle;
use tauri::Manager;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum GameId {
    KGC,
    Other(String),
}

impl std::fmt::Display for GameId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GameId::KGC => write!(f, "kgc"),
            GameId::Other(s) => write!(f, "{}", s),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum GameEngine {
    Unity,
    Unreal,
    Godot,
    #[serde(rename = "cocos2djs")]
    Cocos2dJS,
    Other(String),
    Unknown,
}

impl std::fmt::Display for GameEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GameEngine::Unity => write!(f, "unity"),
            GameEngine::Unreal => write!(f, "unreal"),
            GameEngine::Godot => write!(f, "godot"),
            GameEngine::Cocos2dJS => write!(f, "cocos2djs"),
            GameEngine::Other(s) => write!(f, "{}", s),
            GameEngine::Unknown => write!(f, "unknown"),
        }
    }
}

impl GameEngine {
    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "unity" => GameEngine::Unity,
            "unreal" => GameEngine::Unreal,
            "godot" => GameEngine::Godot,
            "cocos2djs" | "cocos2d-js" | "cocos" => GameEngine::Cocos2dJS,
            "unknown" | "" => GameEngine::Unknown,
            other => GameEngine::Other(other.to_string()),
        }
    }
}

/// Serializable configuration for a game profile
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameProfileConfig {
    pub id: String,
    pub name: String,
    pub package_id: Option<String>,
    pub game_engine: Option<GameEngine>,
    pub icon_path: Option<String>,
    pub aes_key: Option<String>,
    #[serde(default)]
    pub api_headers: HashMap<String, String>,
    pub api_body_template: Option<serde_json::Value>,
    #[serde(default)]
    pub cdn_regex: String,
    #[serde(default)]
    pub is_builtin: bool,
}

pub trait GameProfile: Send + Sync {
    fn id(&self) -> GameId;
    fn name(&self) -> String;
    fn package_id(&self) -> Option<String> { None }
    fn game_engine(&self) -> GameEngine { GameEngine::Unknown }
    fn is_builtin(&self) -> bool { false }
    fn get_aes_key(&self) -> Result<String, String>;
    fn get_api_headers(&self) -> HashMap<String, String>;
    fn get_default_api_body(&self) -> serde_json::Value;
    fn get_cdn_regex(&self) -> String;

    // Optional overrides
    fn get_api_url_path(&self, full_url: &str) -> String {
        if let Ok(parsed) = url::Url::parse(full_url) {
            parsed.path().to_string()
        } else {
            full_url.to_string()
        }
    }
}

/// A generic game profile created from configuration
pub struct GenericGameProfile {
    config: GameProfileConfig,
}

impl GenericGameProfile {
    pub fn new(config: GameProfileConfig) -> Self {
        Self { config }
    }
}

impl GameProfile for GenericGameProfile {
    fn id(&self) -> GameId {
        GameId::Other(self.config.id.clone())
    }

    fn name(&self) -> String {
        self.config.name.clone()
    }

    fn package_id(&self) -> Option<String> {
        self.config.package_id.clone()
    }

    fn game_engine(&self) -> GameEngine {
        self.config.game_engine.clone().unwrap_or(GameEngine::Unknown)
    }

    fn is_builtin(&self) -> bool {
        self.config.is_builtin
    }

    fn get_aes_key(&self) -> Result<String, String> {
        self.config
            .aes_key
            .clone()
            .ok_or_else(|| "No AES key configured for this profile".to_string())
    }

    fn get_api_headers(&self) -> HashMap<String, String> {
        self.config.api_headers.clone()
    }

    fn get_default_api_body(&self) -> serde_json::Value {
        self.config
            .api_body_template
            .clone()
            .unwrap_or(serde_json::json!({}))
    }

    fn get_cdn_regex(&self) -> String {
        self.config.cdn_regex.clone()
    }
}

pub struct GameManager {
    active_game: Arc<Mutex<GameId>>,
    profiles: HashMap<String, Arc<dyn GameProfile>>,
    app_handle: Option<AppHandle>,
}

impl GameManager {
    pub fn new() -> Self {
        Self {
            active_game: Arc::new(Mutex::new(GameId::KGC)), // Default to KGC
            profiles: HashMap::new(),
            app_handle: None,
        }
    }

    pub fn app_handle(&self) -> Option<&AppHandle> {
        self.app_handle.as_ref()
    }

    pub fn with_app_handle(mut self, app_handle: AppHandle) -> Self {
        self.app_handle = Some(app_handle);
        self
    }

    pub fn initialize(&mut self) {
        // Load profiles from disk if available
        let app_handle = self.app_handle.clone();
        if let Some(app) = app_handle {
            self.load_profiles(&app);
        }
    }

    fn get_profiles_path(app: &AppHandle) -> Option<PathBuf> {
        app.path()
            .app_data_dir()
            .ok()
            .map(|d| d.join("profiles.json"))
    }

    fn load_profiles(&mut self, app: &AppHandle) {
        if let Some(path) = Self::get_profiles_path(app) {
            if path.exists() {
                if let Ok(content) = fs::read_to_string(path) {
                    if let Ok(configs) = serde_json::from_str::<Vec<GameProfileConfig>>(&content) {
                        for config in configs {
                            // Don't overwrite KGC if it's special, but here we assume KGC is registered separately or via config
                            // If user defined a profile with id 'kgc', it typically might conflict or override.
                            // For now, let's treat 'kgc' as reserved or handled by register_profile calls in main.
                            if config.id != "kgc" {
                                self.register_profile(Arc::new(GenericGameProfile::new(config)));
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn save_profile_config(&self, config: GameProfileConfig) -> Result<(), String> {
        let app = self
            .app_handle
            .as_ref()
            .ok_or("App handle not initialized")?;
        let path = Self::get_profiles_path(app).ok_or("Could not resolve profile path")?;

        // Load existing
        let mut configs = if path.exists() {
            let content = fs::read_to_string(&path).unwrap_or_else(|_| "[]".to_string());
            serde_json::from_str::<Vec<GameProfileConfig>>(&content).unwrap_or_default()
        } else {
            Vec::new()
        };

        // Update or Add
        if let Some(idx) = configs.iter().position(|c| c.id == config.id) {
            configs[idx] = config;
        } else {
            configs.push(config);
        }

        // Write back
        let json = serde_json::to_string_pretty(&configs).map_err(|e| e.to_string())?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(path, json).map_err(|e| e.to_string())?;

        Ok(())
    }

    pub fn delete_profile_config(&self, id: &str) -> Result<(), String> {
        let app = self
            .app_handle
            .as_ref()
            .ok_or("App handle not initialized")?;
        let path = Self::get_profiles_path(app).ok_or("Could not resolve profile path")?;

        if !path.exists() {
            return Ok(());
        }

        let content = fs::read_to_string(&path).unwrap_or_else(|_| "[]".to_string());
        let mut configs =
            serde_json::from_str::<Vec<GameProfileConfig>>(&content).unwrap_or_default();

        configs.retain(|c| c.id != id);

        let json = serde_json::to_string_pretty(&configs).map_err(|e| e.to_string())?;
        fs::write(path, json).map_err(|e| e.to_string())?;

        Ok(())
    }

    pub fn register_profile(&mut self, profile: Arc<dyn GameProfile>) {
        self.profiles.insert(profile.id().to_string(), profile);
    }

    pub fn unregister_profile(&mut self, id: &str) {
        self.profiles.remove(id);
    }

    pub fn get_active_profile(&self) -> Option<Arc<dyn GameProfile>> {
        let active_id = self.active_game.lock().unwrap();
        self.profiles.get(&active_id.to_string()).cloned()
    }

    pub fn get_active_id(&self) -> GameId {
        self.active_game.lock().unwrap().clone()
    }

    pub fn set_active_game(&self, id: GameId) -> Result<(), String> {
        if self.profiles.contains_key(&id.to_string()) {
            *self.active_game.lock().unwrap() = id;
            Ok(())
        } else {
            Err(format!("Game profile '{}' not found", id))
        }
    }

    pub fn list_games(&self) -> Vec<(String, String, bool)> {
        self.profiles
            .values()
            .map(|p| (p.id().to_string(), p.name(), p.is_builtin()))
            .collect()
    }

    /// Export a profile config to JSON string (for sharing)
    pub fn export_profile(&self, id: &str) -> Result<String, String> {
        let app = self
            .app_handle
            .as_ref()
            .ok_or("App handle not initialized")?;
        let path = Self::get_profiles_path(app).ok_or("Could not resolve profile path")?;

        if !path.exists() {
            return Err("No profiles found".to_string());
        }

        let content = fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let configs: Vec<GameProfileConfig> =
            serde_json::from_str(&content).map_err(|e| e.to_string())?;

        if let Some(config) = configs.into_iter().find(|c| c.id == id) {
            serde_json::to_string_pretty(&config).map_err(|e| e.to_string())
        } else {
            Err(format!("Profile '{}' not found", id))
        }
    }

    /// Import a profile from JSON string
    pub fn import_profile(&mut self, json: &str) -> Result<GameProfileConfig, String> {
        let config: GameProfileConfig =
            serde_json::from_str(json).map_err(|e| format!("Invalid profile JSON: {}", e))?;

        if config.id.is_empty() {
            return Err("Profile ID cannot be empty".to_string());
        }

        if config.id == "kgc" {
            return Err("Cannot overwrite built-in 'kgc' profile".to_string());
        }

        // Save to disk and register in runtime
        self.save_profile_config(config.clone())?;
        self.register_profile(Arc::new(GenericGameProfile::new(config.clone())));

        Ok(config)
    }
}

pub mod kgc;
pub use kgc::KGCProfile;
