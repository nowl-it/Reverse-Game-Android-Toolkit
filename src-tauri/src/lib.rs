mod c2u;
mod comparator;
mod crypto;
mod dependency_manager;
mod file_watcher;
mod logger;
mod proxy;
mod python_manager;
mod set_app_title;
mod unity;
mod utils;
mod xml_config;

use crate::games::{GameId, GameManager, GameProfileConfig, KGCProfile};
use crate::unity::prefab::prefab_hierarchy;
use c2u::c2u;
use comparator::{compare_projects, ComparisonResult};
use dependency_manager::{check_dependencies, setup_dependencies, setup_dependency};
use file_watcher::{create_watcher_state, *};
use logger::{clear_old_logs, ensure_log_directory, get_recent_logs, write_log_entry};
use proxy::{
    CapturedRequest, CertificateManager, FilterOptions, ProxyConfig, ProxyServerV2, ProxyStatus,
    TrafficStorage,
};
use rustls::crypto::{ring::default_provider, CryptoProvider};
use set_app_title::set_app_title;
use std::sync::{Arc, Mutex};
use tauri::Manager;
use utils::*;
use xml_config::{
    check_unitypy_installed, download_from_manifest, download_xml_bundle,
    download_xml_bundle_from_db, ensure_unitypy_installed, extract_xml_files, fetch_patch_manifest,
    get_xml_directory, install_unitypy, list_xml_files, read_xml_file,
};

pub mod games;

// Proxy state management
pub struct ProxyState {
    server: Arc<tokio::sync::Mutex<Option<Arc<ProxyServerV2>>>>,
    cert_manager: Arc<CertificateManager>,
    storage: Arc<TrafficStorage>,
}

impl ProxyState {
    fn new(app_handle: &tauri::AppHandle) -> Result<Self, String> {
        let user_data_dir = app_handle
            .path()
            .app_data_dir()
            .map_err(|e| format!("Failed to get app data dir: {}", e))?;

        let cert_manager = Arc::new(CertificateManager::new(&user_data_dir));
        let storage = Arc::new(
            TrafficStorage::new(&user_data_dir)
                .map_err(|e| format!("Failed to create storage: {}", e))?,
        );

        storage
            .initialize()
            .map_err(|e| format!("Failed to initialize storage: {}", e))?;

        Ok(Self {
            server: Arc::new(tokio::sync::Mutex::new(None)),
            cert_manager,
            storage,
        })
    }
}

// Tauri commands for proxy
#[tauri::command]
async fn proxy_start(
    state: tauri::State<'_, Arc<tokio::sync::Mutex<ProxyState>>>,
    app_handle: tauri::AppHandle,
    config: ProxyConfig,
) -> Result<ProxyStatus, String> {
    let proxy_state = state.lock().await;

    // Stop existing server if running (safety: prevent port leak)
    {
        let server_guard = proxy_state.server.lock().await;
        if let Some(existing) = server_guard.as_ref() {
            let _ = existing.stop().await;
        }
    }

    // Initialize cert manager if not already
    proxy_state.cert_manager.initialize().await?;

    // Create server instance
    let server = Arc::new(ProxyServerV2::new(
        Arc::clone(&proxy_state.cert_manager),
        Arc::clone(&proxy_state.storage),
        app_handle,
    ));

    let status = server.start(config).await?;

    *proxy_state.server.lock().await = Some(server);

    Ok(status)
}

#[tauri::command]
async fn proxy_stop(
    state: tauri::State<'_, Arc<tokio::sync::Mutex<ProxyState>>>,
) -> Result<(), String> {
    let proxy_state = state.lock().await;

    if let Some(server) = proxy_state.server.lock().await.as_ref() {
        server.stop().await?;
    }

    // Keep server instance but it's now stopped (running = false)
    // Don't set to None to allow get_status to still work

    Ok(())
}

#[tauri::command]
async fn proxy_get_status(
    state: tauri::State<'_, Arc<tokio::sync::Mutex<ProxyState>>>,
) -> Result<Option<ProxyStatus>, String> {
    let proxy_state = state.lock().await;
    let server_guard = proxy_state.server.lock().await;

    let result = if let Some(server) = server_guard.as_ref() {
        Some(server.get_status().await)
    } else {
        None
    };

    Ok(result)
}

#[tauri::command]
async fn proxy_get_requests(
    state: tauri::State<'_, Arc<tokio::sync::Mutex<ProxyState>>>,
    filter: Option<FilterOptions>,
) -> Result<Vec<CapturedRequest>, String> {
    let proxy_state = state.lock().await;
    proxy_state.storage.get_requests(filter)
}

#[tauri::command]
async fn proxy_clear_requests(
    state: tauri::State<'_, Arc<tokio::sync::Mutex<ProxyState>>>,
) -> Result<(), String> {
    let proxy_state = state.lock().await;
    proxy_state.storage.clear_all()
}

#[tauri::command]
async fn proxy_find_request_by_path(
    state: tauri::State<'_, Arc<tokio::sync::Mutex<ProxyState>>>,
    path_pattern: String,
) -> Result<Option<CapturedRequest>, String> {
    let proxy_state = state.lock().await;
    proxy_state.storage.find_request_by_path(&path_pattern)
}

#[tauri::command]
async fn proxy_resend_request(
    method: String,
    url: String,
    headers: std::collections::HashMap<String, String>,
    body: Option<String>,
) -> Result<serde_json::Value, String> {
    use reqwest::header::{HeaderName, HeaderValue};

    let client = reqwest::Client::builder()
        .danger_accept_invalid_certs(true)
        .build()
        .map_err(|e| format!("Failed to create client: {}", e))?;

    let mut request = match method.to_uppercase().as_str() {
        "GET" => client.get(&url),
        "POST" => client.post(&url),
        "PUT" => client.put(&url),
        "DELETE" => client.delete(&url),
        "PATCH" => client.patch(&url),
        "HEAD" => client.head(&url),
        _ => return Err(format!("Unsupported method: {}", method)),
    };

    // Add headers
    for (key, value) in headers {
        if let (Ok(name), Ok(val)) = (
            HeaderName::from_bytes(key.as_bytes()),
            HeaderValue::from_str(&value),
        ) {
            request = request.header(name, val);
        }
    }

    // Add body if present
    if let Some(body_data) = body {
        if !body_data.is_empty() {
            request = request.body(body_data);
        }
    }

    let start_time = std::time::Instant::now();
    let response = request
        .send()
        .await
        .map_err(|e| format!("Request failed: {}", e))?;

    let duration = start_time.elapsed().as_millis();
    let status = response.status().as_u16();

    // Get response headers
    let mut response_headers = std::collections::HashMap::new();
    for (key, value) in response.headers() {
        if let Ok(v) = value.to_str() {
            response_headers.insert(key.to_string(), v.to_string());
        }
    }

    // Get response body as bytes
    let body_bytes = response
        .bytes()
        .await
        .map_err(|e| format!("Failed to read response body: {}", e))?;

    // Convert bytes to hex string for encrypted responses
    let body_str = body_bytes
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect::<String>();

    Ok(serde_json::json!({
        "status": status,
        "headers": response_headers,
        "body": body_str,
        "duration": duration,
    }))
}

// Crypto commands
#[tauri::command]
fn decrypt_base64(
    ciphertext: String,
    state: tauri::State<'_, Arc<Mutex<GameManager>>>,
) -> Result<String, String> {
    let manager = state.lock().map_err(|e| e.to_string())?;
    let profile = manager
        .get_active_profile()
        .ok_or("No active game profile")?;
    let key = profile.get_aes_key()?;

    if key.is_empty() {
        return Err("AES key is empty for this profile".to_string());
    }

    // Use key bytes directly (16 ASCII chars = 16 bytes)
    crypto::decrypt_base64(&ciphertext, key.as_bytes())
}

#[tauri::command]
fn decrypt_hex(
    ciphertext: String,
    state: tauri::State<'_, Arc<Mutex<GameManager>>>,
) -> Result<String, String> {
    let manager = state.lock().map_err(|e| e.to_string())?;
    let profile = manager
        .get_active_profile()
        .ok_or("No active game profile")?;
    let key = profile.get_aes_key()?;

    if key.is_empty() {
        return Err("AES key is empty for this profile".to_string());
    }

    // Use key bytes directly (16 ASCII chars = 16 bytes)
    crypto::decrypt_hex(&ciphertext, key.as_bytes())
}

#[tauri::command]
async fn proxy_get_cert_path(
    state: tauri::State<'_, Arc<tokio::sync::Mutex<ProxyState>>>,
) -> Result<String, String> {
    let proxy_state = state.lock().await;
    Ok(proxy_state
        .cert_manager
        .get_ca_cert_path()
        .to_string_lossy()
        .to_string())
}

#[tauri::command]
async fn proxy_get_stats(
    state: tauri::State<'_, Arc<tokio::sync::Mutex<ProxyState>>>,
) -> Result<serde_json::Value, String> {
    let proxy_state = state.lock().await;
    proxy_state.storage.get_stats()
}

// Game Management Commands
#[tauri::command]
fn get_active_game(
    state: tauri::State<'_, Arc<Mutex<GameManager>>>,
) -> Result<String, String> {
    let manager = state.lock().map_err(|e| e.to_string())?;
    Ok(manager.get_active_id().to_string())
}

#[tauri::command]
fn set_active_game(
    state: tauri::State<'_, Arc<Mutex<GameManager>>>,
    game_id: String,
) -> Result<(), String> {
    let manager = state.lock().map_err(|e| e.to_string())?;
    let id = match game_id.as_str() {
        "kgc" => GameId::KGC,
        _ => GameId::Other(game_id),
    };
    manager.set_active_game(id)
}

#[tauri::command]
fn list_games(
    state: tauri::State<'_, Arc<Mutex<GameManager>>>,
) -> Result<Vec<(String, String, bool)>, String> {
    let manager = state.lock().map_err(|e| e.to_string())?;
    Ok(manager.list_games())
}

#[tauri::command]
fn get_profile_config(
    state: tauri::State<'_, Arc<Mutex<GameManager>>>,
    id: String,
) -> Result<GameProfileConfig, String> {
    let manager = state.lock().map_err(|e| e.to_string())?;
    // let profiles = manager.list_games(); // This just gives (id, name)
                                         // We need access to the actual profile config.
                                         // Manager stores `Arc<dyn GameProfile>`.
                                         // We need to cast it or change how we store/retrieve.
                                         // GenericGameProfile has config.
                                         // But KGCProfile might not.
                                         // We can't easily return GameProfileConfig for KGCProfile unless we implement it.
                                         // For now, let's only support editing GenericGameProfile.
                                         // And we need to downcast or similar.
                                         // Or better, let generic profile expose config?
                                         // But the trait doesn't expose config.
                                         // Simple solution: Read from disk again since we only edit user profiles!
                                         // The `save_profile` writes to disk.
                                         // So `get_profile_config` should read from disk.
    let app = manager
        .app_handle()
        .ok_or("App handle not initialized")?;
    let path = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("profiles.json");

    if path.exists() {
        let content = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let configs: Vec<GameProfileConfig> =
            serde_json::from_str(&content).map_err(|e| e.to_string())?;
        if let Some(config) = configs.into_iter().find(|c| c.id == id) {
            return Ok(config);
        }
    }

    Err("Profile configuration not found (built-in profiles cannot be edited)".to_string())
}

#[tauri::command]
fn save_profile(
    state: tauri::State<'_, Arc<Mutex<GameManager>>>,
    config: GameProfileConfig,
) -> Result<(), String> {
    let mut manager = state.lock().map_err(|e| e.to_string())?;
    manager.save_profile_config(config.clone())?;
    // Register/update the single profile in runtime
    use crate::games::GenericGameProfile;
    manager.register_profile(Arc::new(GenericGameProfile::new(config)));
    Ok(())
}

#[tauri::command]
fn delete_profile(
    state: tauri::State<'_, Arc<Mutex<GameManager>>>,
    id: String,
) -> Result<(), String> {
    let mut manager = state.lock().map_err(|e| e.to_string())?;
    manager.delete_profile_config(&id)?;
    manager.unregister_profile(&id);
    Ok(())
}

/*
#[tauri::command]
fn get_profiles(
    _state: tauri::State<'_, Arc<Mutex<GameManager>>>,
) -> Result<Vec<GameProfileConfig>, String> {
    // This requires reading from disk or returning config from runtime profiles (which we don't store as config directly for KGC)
    // So better to just read from disk for the editable ones.
    // But I didn't expose "read_profiles_from_disk" in manager.
    // I will add this command but maybe it will fail if I don't implement it in mod.rs?
    // I will implement a rudimentary version here or skip it until I fix mod.rs
    // Let's skip `get_profiles` for now and rely on `list_games` which gives IDs.
    // Actually, the UI needs full config to edit.
    // I will skip implementation here and do a proper fix in mod.rs in next step or use `read_to_string` here?
    // Using `read_to_string` here is safe enough.
    // But I need the path.
    // I can get the path from app handle.
    // But I don't have app handle in this command easily unless I pass it or manager exposes it.
    // Manager has it but it is private?
    // Let's implement this later.
    Ok(vec![])
}
*/

// Profile icon saving
#[tauri::command]
fn save_profile_icon(
    app_handle: tauri::AppHandle,
    profile_id: String,
    icon_data: Vec<u8>,
    extension: String,
) -> Result<String, String> {
    let icons_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to get app data dir: {}", e))?
        .join("profile_icons");

    std::fs::create_dir_all(&icons_dir).map_err(|e| format!("Failed to create icons dir: {}", e))?;

    let filename = format!("{}.{}", profile_id, extension);
    let icon_path = icons_dir.join(&filename);

    std::fs::write(&icon_path, &icon_data)
        .map_err(|e| format!("Failed to write icon file: {}", e))?;

    Ok(icon_path.to_string_lossy().to_string())
}

// Comparison command
#[tauri::command]
fn compare_unity_projects(
    old_path: String,
    new_path: String,
    filter_pattern: Option<String>,
) -> Result<ComparisonResult, String> {
    compare_projects(&old_path, &new_path, filter_pattern)
}

// Profile import/export commands
#[tauri::command]
fn export_profile_json(
    state: tauri::State<'_, Arc<Mutex<GameManager>>>,
    id: String,
) -> Result<String, String> {
    let manager = state.lock().map_err(|e| e.to_string())?;
    manager.export_profile(&id)
}

#[tauri::command]
fn import_profile_json(
    state: tauri::State<'_, Arc<Mutex<GameManager>>>,
    json: String,
) -> Result<GameProfileConfig, String> {
    let mut manager = state.lock().map_err(|e| e.to_string())?;
    manager.import_profile(&json)
}

// Get active game's package ID (replaces hardcoded APP_PACKAGE_ID)
#[tauri::command]
fn get_active_package_id(
    state: tauri::State<'_, Arc<Mutex<GameManager>>>,
) -> Result<Option<String>, String> {
    let manager = state.lock().map_err(|e| e.to_string())?;
    let profile = manager
        .get_active_profile()
        .ok_or("No active game profile")?;
    Ok(profile.package_id())
}

// Get active game's engine type
#[tauri::command]
fn get_active_game_engine(
    state: tauri::State<'_, Arc<Mutex<GameManager>>>,
) -> Result<String, String> {
    let manager = state.lock().map_err(|e| e.to_string())?;
    let profile = manager
        .get_active_profile()
        .ok_or("No active game profile")?;
    Ok(profile.game_engine().to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Initialize rustls crypto provider (required for rustls 0.23+)
    // This must be called before any rustls functionality is used
    if let Err(e) = CryptoProvider::install_default(default_provider()) {
        eprintln!(
            "[WARN] Failed to install default crypto provider (may already be set): {:?}",
            e
        );
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        .setup(|app| {
            // Initialize proxy state
            let proxy_state = ProxyState::new(app.handle())?;
            app.manage(Arc::new(tokio::sync::Mutex::new(proxy_state)));

            // Initialize Game Manager
            let mut game_manager = GameManager::new()
                .with_app_handle(app.handle().clone());

            game_manager.register_profile(Arc::new(KGCProfile::new()));
            game_manager.initialize(); // Load user profiles

            app.manage(Arc::new(Mutex::new(game_manager)));

            Ok(())
        })
        .manage(create_watcher_state())
        .invoke_handler(tauri::generate_handler![
            get_app_versions,
            download_app,
            check_asset_ripper,
            check_apkeep,
            check_all_tools,
            check_dependencies,
            setup_dependencies,
            setup_dependency,
            c2u,
            run_il2cpp_dumper,
            extract_il2cpp_files_from_xapk,
            set_app_title,
            check_path_exists,
            check_is_directory,
            read_directory,
            read_file_as_bytes,
            read_text_file,
            write_text_file,
            crop_image_from_bytes,
            optimize_image_bytes,
            parse_asset_file,
            get_file_tree,
            start_watching,
            stop_watching,
            get_file_info,
            read_file_content,
            open_in_system,
            select_project_folder,
            export_hero_avatar,
            export_hero_skin_image,
            export_heroes_bulk,
            export_all_images,
            ensure_log_directory,
            write_log_entry,
            get_recent_logs,
            clear_old_logs,
            prefab_hierarchy,
            // Proxy commands
            proxy_start,
            proxy_stop,
            proxy_get_status,
            proxy_get_requests,
            proxy_clear_requests,
            proxy_find_request_by_path,
            proxy_resend_request,
            proxy_get_cert_path,
            proxy_get_stats,
            // Crypto commands
            decrypt_base64,
            decrypt_hex,
            // XML Config commands
            download_xml_bundle,
            download_xml_bundle_from_db,
            extract_xml_files,
            list_xml_files,
            read_xml_file,
            get_xml_directory,
            fetch_patch_manifest,
            download_from_manifest,
            check_unitypy_installed,
            ensure_unitypy_installed,
            install_unitypy,
            // Comparison commands
            compare_unity_projects,
            // Game Manager commands
            get_active_game,
            set_active_game,
            list_games,
            save_profile,
            delete_profile,
            get_profile_config,
            export_profile_json,
            import_profile_json,
            get_active_package_id,
            get_active_game_engine,
            save_profile_icon,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
