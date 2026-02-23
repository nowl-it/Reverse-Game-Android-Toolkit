use crate::crypto;
use crate::games::GameManager;
use crate::python_manager;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct XmlBundleInfo {
    pub base_url: String,
    pub hash: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct XmlBundleDownloadResult {
    pub bundle_path: String,
    pub base_url: String,
    pub download_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct XmlFile {
    pub name: String,
    pub content: String,
    pub size: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestEntry {
    pub name: String,
    pub hash: String,
    pub url: Option<String>,
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatchManifest {
    pub entries: Vec<ManifestEntry>,
    pub base_url: String,
    pub version: String,
    pub fetched_at: Option<i64>, // Unix timestamp
}

// Global cache for manifest
static MANIFEST_CACHE: OnceLock<Mutex<Option<PatchManifest>>> = OnceLock::new();

/// Save manifest to cache file in app data directory
fn save_manifest_cache(app_handle: &AppHandle, manifest: &PatchManifest) -> Result<(), String> {
    let app_data_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to get app data dir: {}", e))?;

    fs::create_dir_all(&app_data_dir).map_err(|e| e.to_string())?;

    let cache_file = app_data_dir.join("manifest_cache.json");
    let json = serde_json::to_string_pretty(manifest).map_err(|e| e.to_string())?;
    fs::write(&cache_file, json).map_err(|e| e.to_string())?;

    // Update in-memory cache
    let cache_mutex = MANIFEST_CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(mut cache) = cache_mutex.lock() {
        *cache = Some(manifest.clone());
    }

    println!("[XML] ✓ Manifest cached to {:?}", cache_file);
    Ok(())
}

/// Load manifest from cache file
fn load_manifest_cache(app_handle: &AppHandle) -> Option<PatchManifest> {
    // Try in-memory cache first
    if let Some(cache_mutex) = MANIFEST_CACHE.get() {
        if let Ok(cache) = cache_mutex.lock() {
            if let Some(ref manifest) = *cache {
                println!("[XML] ✓ Using in-memory cache");
                return Some(manifest.clone());
            }
        }
    }

    // Try file cache
    let app_data_dir = app_handle.path().app_data_dir().ok()?;
    let cache_file = app_data_dir.join("manifest_cache.json");

    if !cache_file.exists() {
        return None;
    }

    let json = fs::read_to_string(&cache_file).ok()?;
    let manifest: PatchManifest = serde_json::from_str(&json).ok()?;

    // Update in-memory cache
    let cache_mutex = MANIFEST_CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(mut cache) = cache_mutex.lock() {
        *cache = Some(manifest.clone());
    }

    println!("[XML] ✓ Loaded manifest from cache file");
    Some(manifest)
}

/// Try to get request body from proxy database
async fn try_get_request_body_from_db(
    app_handle: &AppHandle,
    path_pattern: &str,
) -> Result<Option<(serde_json::Value, std::collections::HashMap<String, String>)>, String> {
    // Get proxy storage from app state
    use crate::proxy::TrafficStorage;

    let user_data_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to get app data dir: {}", e))?;

    let storage = TrafficStorage::new(&user_data_dir)?;

    println!(
        "[XML] Searching database for path pattern: '{}'",
        path_pattern
    );

    match storage.find_request_by_path(path_pattern)? {
        Some(request) => {
            println!("[XML] Found request: {} {}", request.method, request.path);
            println!("[XML] Request headers: {:?}", request.request_headers);
            println!(
                "[XML] Request body length: {}",
                request.request_body.as_ref().map(|b| b.len()).unwrap_or(0)
            );

            if let Some(body) = request.request_body {
                // First try to parse as JSON directly
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(&body) {
                    println!(
                        "[XML] Parsed JSON body directly: {}",
                        serde_json::to_string(&json).unwrap_or_default()
                    );
                    return Ok(Some((json, request.request_headers)));
                }

                // Body might be encrypted hex, try to decrypt
                println!("[XML] Body is not plain JSON, attempting to decrypt (hex)...");

                let key = {
                    let game_manager = app_handle.state::<std::sync::Arc<std::sync::Mutex<GameManager>>>();
                    let manager = game_manager.lock().map_err(|e| e.to_string())?;
                    let profile = manager.get_active_profile().ok_or("No active game profile")?;
                    profile.get_aes_key()?
                };

                if key.is_empty() {
                    return Err("Game AES Key is empty".to_string());
                }

                match crypto::decrypt_hex(&body, key.as_bytes()) {
                    Ok(decrypted) => {
                        println!("[XML] ✓ Decrypted request body: {}", decrypted);

                        // Now try to parse decrypted body as JSON
                        match serde_json::from_str::<serde_json::Value>(&decrypted) {
                            Ok(json) => {
                                println!("[XML] ✓ Parsed decrypted JSON body");
                                Ok(Some((json, request.request_headers)))
                            }
                            Err(e) => {
                                println!("[XML] Failed to parse decrypted body as JSON: {}", e);
                                Ok(None)
                            }
                        }
                    }
                    Err(e) => {
                        println!("[XML] Failed to decrypt body: {}", e);
                        Ok(None)
                    }
                }
            } else {
                println!("[XML] Request has no body");
                Ok(None)
            }
        }
        None => {
            println!("[XML] No matching request found in database");
            Ok(None)
        }
    }
}

/// Download XML bundle from Game CDN
#[tauri::command]
pub async fn download_xml_bundle(
    base_url: String,
    hash: String,
    name: String,
    output_path: String,
) -> Result<String, String> {
    let candidates = vec![
        format!("{}_{}", name, hash), // Most likely for versioned bundles
        hash.clone(),                 // Hash-only naming
        name.clone(),                 // Simple naming
    ];

    for filename in candidates {
        let url = format!("{}{}", base_url, filename);
        println!("[XML] Trying {}...", url);

        match reqwest::get(&url).await {
            Ok(response) => {
                if response.status().is_success() {
                    println!("[XML] ✓ Found bundle at {}", url);

                    let bytes = response.bytes().await.map_err(|e| e.to_string())?;
                    fs::write(&output_path, &bytes).map_err(|e| e.to_string())?;

                    println!("[XML] ✓ Saved to {}", output_path);
                    return Ok(output_path);
                } else {
                    println!("[XML] ✗ Status: {}", response.status());
                }
            }
            Err(e) => {
                println!("[XML] ✗ Error: {}", e);
            }
        }
    }

    Err("Could not download bundle from any candidate URL".to_string())
}

/// Extract XML files from Unity bundle using Python + UnityPy
#[tauri::command]
pub async fn extract_xml_files(
    bundle_path: String,
    output_dir: String,
) -> Result<Vec<String>, String> {
    if !Path::new(&bundle_path).exists() {
        return Err("Bundle file not found".to_string());
    }

    // Create output directory
    fs::create_dir_all(&output_dir).map_err(|e| e.to_string())?;

    println!("[XML] Extracting XML files from Unity bundle...");
    println!("[XML] Bundle: {}", bundle_path);
    println!("[XML] Output: {}", output_dir);

    // Try bundled extractor executable first
    let output = match python_manager::get_extractor_executable().await {
        Ok(extractor_exe) => {
            println!("[XML] Using bundled extractor: {:?}", extractor_exe);

            // Execute standalone binary with arguments
            tokio::process::Command::new(&extractor_exe)
                .arg(&bundle_path)
                .arg(&output_dir)
                .output()
                .await
                .map_err(|e| format!("Failed to execute extractor: {}", e))?
        }
        Err(_) => {
            // Fallback to Python + script approach
            println!("[XML] Bundled extractor not available, using Python fallback...");

            let python_exe = python_manager::get_python_executable().await?;

            // Ensure UnityPy is installed
            if !python_manager::check_unitypy_installed(&python_exe).await? {
                println!("[XML] Installing UnityPy...");
                python_manager::install_unitypy(&python_exe).await?;
            }

            println!("[XML] Python: {:?}", python_exe);

            // Path to bundled Python script
            let script_path = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("src")
                .join("utils")
                .join("extract_xml.py");

            if !script_path.exists() {
                return Err(format!(
                    "Python extraction script not found: {:?}",
                    script_path
                ));
            }

            println!("[XML] Using Python script: {:?}", script_path);

            // Execute Python script with arguments
            tokio::process::Command::new(&python_exe)
                .arg(&script_path)
                .arg(&bundle_path)
                .arg(&output_dir)
                .output()
                .await
                .map_err(|e| format!("Failed to execute Python script: {}", e))?
        }
    };

    // Parse output
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    println!("[XML] Python stdout:\n{}", stdout);
    if !stderr.is_empty() {
        println!("[XML] Python stderr:\n{}", stderr);
    }

    if !output.status.success() {
        return Err(format!("Python extraction failed:\n{}", stderr));
    }

    // Parse extracted filenames from output
    let mut extracted_files = Vec::new();
    for line in stdout.lines() {
        if line.starts_with("[EXTRACTED]") {
            let filename = line.strip_prefix("[EXTRACTED]").unwrap_or("").to_string();
            if !filename.is_empty() {
                extracted_files.push(filename);
            }
        }
    }

    if extracted_files.is_empty() {
        return Err("No XML files were extracted".to_string());
    }

    println!("[XML] ✓ Extracted {} XML files", extracted_files.len());
    Ok(extracted_files)
}

/// Helper function to find a byte pattern in a slice (kept for other uses)
#[allow(dead_code)]
fn find_pattern(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }

    for i in 0..=(haystack.len() - needle.len()) {
        if &haystack[i..i + needle.len()] == needle {
            return Some(i);
        }
    }
    None
}

/// Extract TextAsset name from Unity object data (kept for potential fallback)
#[allow(dead_code)]
fn extract_text_asset_name(data: &[u8], fallback_idx: usize) -> String {
    // Unity TextAsset structure typically has m_Name as one of first fields
    // Try to find UTF-8 string that looks like a name

    // Search for "m_Name" marker in data
    if let Some(pos) = find_pattern(data, b"m_Name") {
        // After marker, there's usually an int32 for string length, then the string
        let start = pos + 6; // After "m_Name"

        if start + 4 < data.len() {
            // Try to read string length (little-endian int32)
            let len = u32::from_le_bytes([
                data[start],
                data[start + 1],
                data[start + 2],
                data[start + 3],
            ]) as usize;

            let str_start = start + 4;

            if len > 0 && len < 256 && str_start + len <= data.len() {
                if let Ok(name) = std::str::from_utf8(&data[str_start..str_start + len]) {
                    if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_') {
                        return name.to_string();
                    }
                }
            }
        }
    }

    // Fallback: search for any reasonable UTF-8 string near the beginning
    for i in 0..data.len().min(200) {
        for len in 5..50 {
            if i + len > data.len() {
                break;
            }

            if let Ok(s) = std::str::from_utf8(&data[i..i + len]) {
                if s.chars().all(|c| c.is_alphanumeric() || c == '_')
                    && s.len() >= 5
                    && s.chars().any(|c| c.is_alphabetic())
                {
                    return s.to_string();
                }
            }
        }
    }

    format!("config_{}", fallback_idx)
}

/// Extract TextAsset content (m_Script field) from Unity object data
#[allow(dead_code)]
fn extract_text_asset_content(data: &[u8]) -> Result<String, String> {
    // Unity TextAsset structure:
    // - m_Name (string)
    // - m_Script (string or byte array containing the actual text content)

    // Search for "m_Script" marker
    if let Some(pos) = find_pattern(data, b"m_Script") {
        let start = pos + 8; // After "m_Script"

        if start + 4 < data.len() {
            // Read string/array length
            let len = u32::from_le_bytes([
                data[start],
                data[start + 1],
                data[start + 2],
                data[start + 3],
            ]) as usize;

            let content_start = start + 4;

            if len > 0 && content_start + len <= data.len() {
                let content_bytes = &data[content_start..content_start + len];

                // Try to decode as UTF-8
                match std::str::from_utf8(content_bytes) {
                    Ok(s) => return Ok(s.to_string()),
                    Err(_) => {
                        // Sometimes Unity stores with null terminators, try to clean
                        let cleaned: Vec<u8> = content_bytes
                            .iter()
                            .copied()
                            .take_while(|&b| b != 0)
                            .collect();

                        if let Ok(s) = std::str::from_utf8(&cleaned) {
                            return Ok(s.to_string());
                        }
                    }
                }
            }
        }
    }

    // Fallback: search for XML declaration directly in data
    if let Some(xml_pos) = find_pattern(data, b"<?xml") {
        // Find end of XML
        let mut end_pos = data.len();

        // Look for next null byte or end of reasonable XML size
        for i in xml_pos..data.len().min(xml_pos + 1_000_000) {
            if data[i] == 0 {
                end_pos = i;
                break;
            }
        }

        if let Ok(xml_str) = std::str::from_utf8(&data[xml_pos..end_pos]) {
            // Find actual XML end by last closing tag
            if let Some(last_close) = xml_str.rfind("</") {
                if let Some(tag_end) = xml_str[last_close..].find('>') {
                    let xml_end = last_close + tag_end + 1;
                    return Ok(xml_str[..xml_end].to_string());
                }
            }
        }
    }

    Err("Could not extract content from TextAsset".to_string())
}

/// List all XML files in a directory
#[tauri::command]
pub async fn list_xml_files(directory: String) -> Result<Vec<XmlFile>, String> {
    let path = Path::new(&directory);

    if !path.exists() {
        return Err("Directory not found".to_string());
    }

    let mut xml_files = Vec::new();

    for entry in fs::read_dir(path).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let file_path = entry.path();

        if file_path.extension().and_then(|s| s.to_str()) == Some("xml") {
            let content = fs::read_to_string(&file_path).map_err(|e| e.to_string())?;
            let size = content.len();
            let name = file_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("unknown")
                .to_string();

            xml_files.push(XmlFile {
                name,
                content,
                size,
            });
        }
    }

    xml_files.sort_by(|a, b| a.name.cmp(&b.name));

    Ok(xml_files)
}

/// Read a specific XML file
#[tauri::command]
pub async fn read_xml_file(file_path: String) -> Result<String, String> {
    fs::read_to_string(&file_path).map_err(|e| e.to_string())
}

/// Get XML bundle info from app data directory
#[tauri::command]
pub fn get_xml_directory(app_handle: AppHandle) -> Result<String, String> {
    let app_data = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?;

    let xml_dir = app_data.join("xml");

    // Create directory if it doesn't exist
    fs::create_dir_all(&xml_dir).map_err(|e| e.to_string())?;

    xml_dir
        .to_str()
        .ok_or("Invalid path".to_string())
        .map(|s| s.to_string())
}

/// Fetch patch manifest from Game API
#[tauri::command]
pub async fn fetch_patch_manifest(
    app_handle: AppHandle,
    api_url: String,
    auth_token: Option<String>,
    use_cache: Option<bool>,
) -> Result<PatchManifest, String> {
    let use_cache = use_cache.unwrap_or(true);

    // Try cache first if enabled
    if use_cache {
        if let Some(cached) = load_manifest_cache(&app_handle) {
            // Check if cache is still valid (within 24 hours)
            if let Some(fetched_at) = cached.fetched_at {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs() as i64;

                let age_hours = (now - fetched_at) / 3600;

                if age_hours < 24 {
                    println!("[XML] ✓ Using cached manifest ({} hours old)", age_hours);
                    return Ok(cached);
                } else {
                    println!(
                        "[XML] Cache expired ({} hours old), fetching fresh",
                        age_hours
                    );
                }
            }
        }
    }

    // Fetch from API
    println!("[XML] Fetching manifest from {}...", api_url);

    // Extract path from api_url for database lookup
    let api_path = if let Ok(parsed_url) = url::Url::parse(&api_url) {
        parsed_url.path().to_string()
    } else {
        "/auth/getPatchFolder".to_string() // fallback
    };

    // Try to get request body and headers from proxy database first
    let (body, saved_headers) = match try_get_request_body_from_db(&app_handle, &api_path).await {
        Ok(Some((saved_body, headers))) => {
            println!("[XML] ✓ Using request body and headers from proxy database");
            (saved_body, Some(headers))
        }
        Ok(None) => {
            println!("[XML] No saved request in database, using default body");

            let body = {
                let game_manager = app_handle.state::<std::sync::Arc<std::sync::Mutex<GameManager>>>();
                let manager = game_manager.lock().map_err(|e| e.to_string())?;
                let profile = manager.get_active_profile().ok_or("No active game profile")?;
                profile.get_default_api_body()
            };

            (
                body,
                None,
            )
        }
        Err(e) => {
            println!("[XML] Warning: Failed to query database: {}", e);

            let body = {
                let game_manager = app_handle.state::<std::sync::Arc<std::sync::Mutex<GameManager>>>();
                let manager = game_manager.lock().map_err(|e| e.to_string())?;
                let profile = manager.get_active_profile().ok_or("No active game profile")?;
                profile.get_default_api_body()
            };

            (
                body,
                None,
            )
        }
    };

    println!(
        "[XML] Request body: {}",
        serde_json::to_string(&body).unwrap_or_default()
    );

    let client = reqwest::Client::builder()
        .user_agent("ProductName/165.0.00.0 CFNetwork/3860.300.31 Darwin/25.2.0")
        .build()
        .map_err(|e| format!("Failed to create client: {}", e))?;

    // Build request with saved headers if available
    let mut request = client.post(&api_url);

    if let Some(headers) = saved_headers {
        // Use headers from database (excluding host, content-length, etc)
        let skip_headers = ["host", "content-length", "connection", "accept-encoding"];

        for (key, value) in headers.iter() {
            let key_lower = key.to_lowercase();
            if !skip_headers.contains(&key_lower.as_str()) {
                println!("[XML] Using saved header: {}: {}", key, value);
                request = request.header(key, value);
            }
        }
    } else {
        // Use default headers from active game profile
        let headers = {
            let game_manager = app_handle.state::<std::sync::Arc<std::sync::Mutex<GameManager>>>();
            let manager = game_manager.lock().map_err(|e| e.to_string())?;
            let profile = manager.get_active_profile().ok_or("No active game profile")?;
            profile.get_api_headers()
        };

        for (key, value) in headers {
            request = request.header(key, value);
        }
    }

    request = request.json(&body);

    // Add auth token if provided (override saved auth if present)
    if let Some(token) = auth_token {
        request = request.header("Authorization", format!("Bearer {}", token));
    }

    let response = request
        .send()
        .await
        .map_err(|e| format!("Request failed: {}", e))?;

    let status = response.status();

    // Get AES key for decryption (needed for both success and error responses)
    let key = {
        let game_manager = app_handle.state::<std::sync::Arc<std::sync::Mutex<GameManager>>>();
        let manager = game_manager.lock().map_err(|e| e.to_string())?;
        let profile = manager.get_active_profile().ok_or("No active game profile")?;
        profile.get_aes_key()?
    };

    if key.is_empty() {
        return Err("Game AES Key is empty".to_string());
    }

    if !status.is_success() {
        // Error response is also encrypted as binary bytes
        let encrypted_bytes = response.bytes().await.unwrap_or_else(|_| vec![].into());

        // Convert bytes to hex string for decryption
        let encrypted_hex = hex::encode(&encrypted_bytes);

        let error_message = if !encrypted_hex.is_empty() {
            match crypto::decrypt_hex(&encrypted_hex, key.as_bytes()) {
                Ok(decrypted) => {
                    println!("[XML] ✓ Decrypted error response: {}", decrypted);
                    decrypted
                }
                Err(e) => {
                    format!(
                        "Failed to decrypt error ({}): showing first 100 bytes as hex: {}",
                        e,
                        encrypted_hex.chars().take(200).collect::<String>()
                    )
                }
            }
        } else {
            "Empty error response".to_string()
        };

        eprintln!("[XML] ✗ API Error ({}): {}", status, error_message);
        return Err(format!(
            "API returned status: {} - {}",
            status, error_message
        ));
    }

    // Get encrypted response body as bytes (not text!)
    let encrypted_bytes = response
        .bytes()
        .await
        .map_err(|e| format!("Failed to read response: {}", e))?;

    // Convert to hex string
    let encrypted_hex = hex::encode(&encrypted_bytes);

    println!(
        "[XML] ✓ Received encrypted response ({} bytes)",
        encrypted_bytes.len()
    );

    // Decrypt with AES-128-ECB
    let decrypted = crypto::decrypt_hex(&encrypted_hex, key.as_bytes())
        .map_err(|e| format!("Decryption failed: {}", e))?;

    println!("[XML] ✓ Decrypted response ({} bytes)", decrypted.len());

    // Parse decrypted JSON
    let json: serde_json::Value = serde_json::from_str(&decrypted)
        .map_err(|e| format!("Failed to parse decrypted JSON: {}", e))?;

    println!("[XML] ✓ Parsed manifest");

    // Parse manifest entries
    let mut entries = Vec::new();
    let mut base_url = String::new();

    if let Some(obj) = json.as_object() {
        for (key, value) in obj.iter() {
            if key == "baseUrl" || key == "base_url" {
                base_url = value.as_str().unwrap_or("").to_string();
                continue;
            }

            if let Some(entry_obj) = value.as_object() {
                let hash = entry_obj
                    .get("hash")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();

                let url = entry_obj
                    .get("url")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());

                let size = entry_obj.get("size").and_then(|v| v.as_u64());

                entries.push(ManifestEntry {
                    name: key.clone(),
                    hash,
                    url,
                    size,
                });
            }
        }
    }

    entries.sort_by(|a, b| a.name.cmp(&b.name));

    // Add timestamp
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;

    let manifest = PatchManifest {
        entries,
        base_url: base_url.clone(),
        version: "latest".to_string(),
        fetched_at: Some(now),
    };

    // Save to cache
    if let Err(e) = save_manifest_cache(&app_handle, &manifest) {
        println!("[XML] Warning: Failed to save cache: {}", e);
    }

    Ok(manifest)
}

/// Get base_url from proxy database by scanning all request URLs for CDN pattern
async fn get_base_url_from_db(app_handle: &AppHandle) -> Result<String, String> {
    use crate::proxy::TrafficStorage;

    let user_data_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to get app data dir: {}", e))?;

    let storage = TrafficStorage::new(&user_data_dir)?;

    println!("[XML] Scanning all request URLs in database for CDN pattern...");

    let request_urls = storage.get_all_request_urls()?;

    println!("[XML] Found {} requests to scan", request_urls.len());

    // Get regex from active game profile
    let regex_pattern = {
        let game_manager = app_handle.state::<std::sync::Arc<std::sync::Mutex<GameManager>>>();
        let manager = game_manager.lock().map_err(|e| e.to_string())?;
        let profile = manager.get_active_profile().ok_or("No active game profile")?;
        profile.get_cdn_regex()
    };

    let re = regex::Regex::new(&regex_pattern).map_err(|e| format!("Failed to compile regex: {}", e))?;

    // Scan all request URLs
    for (idx, url) in request_urls.iter().enumerate() {
        // Check if URL matches CDN pattern
        if let Some(matched) = re.find(url) {
            let cdn_url = matched.as_str().to_string();

            // Skip if PLATFORM_2 ends with .txt
            if cdn_url.ends_with(".txt") {
                println!("[XML] Skipping .txt file: {}", cdn_url);
                continue;
            }

            println!("[XML] ✓ Found CDN URL in request #{}: {}", idx + 1, cdn_url);

            // Remove last path segment (PLATFORM_2 or file name)
            let base_url = if let Some(last_slash_pos) = cdn_url.rfind('/') {
                cdn_url[..last_slash_pos].to_string()
            } else {
                cdn_url
            };

            println!("[XML] ✓ Extracted base_url: {}", base_url);
            return Ok(base_url);
        }
    }

    Err("No CDN URL matching pattern found in any request".to_string())
}

/// Download XML bundle from proxy database base_url
/// Automatically queries database to find base_url from getPatchFolder response
#[tauri::command]
pub async fn download_xml_bundle_from_db(
    app_handle: AppHandle,
    output_dir: String,
) -> Result<XmlBundleDownloadResult, String> {
    // Get base_url from database
    let base_url = get_base_url_from_db(&app_handle).await?;

    // Remove trailing slash and any existing filename
    let base_url_clean = base_url.trim_end_matches('/');

    // Construct URL by appending "xml"
    let xml_url = format!("{}/xml", base_url_clean);

    println!("[XML] Downloading XML bundle from: {}", xml_url);

    match reqwest::get(&xml_url).await {
        Ok(response) => {
            if response.status().is_success() {
                println!("[XML] ✓ Found XML bundle at {}", xml_url);

                let bytes = response.bytes().await.map_err(|e| e.to_string())?;

                // Create output directory
                std::fs::create_dir_all(&output_dir).map_err(|e| e.to_string())?;

                // Save to xml_bundle file
                let output_path = format!("{}/xml_bundle", output_dir);
                std::fs::write(&output_path, &bytes).map_err(|e| e.to_string())?;

                println!("[XML] ✓ Saved XML bundle to {}", output_path);
                println!("[XML] Bundle size: {} bytes", bytes.len());

                Ok(XmlBundleDownloadResult {
                    bundle_path: output_path,
                    base_url: base_url.clone(),
                    download_url: xml_url,
                })
            } else {
                Err(format!(
                    "HTTP {}: Failed to download XML bundle",
                    response.status()
                ))
            }
        }
        Err(e) => Err(format!("Request failed: {}", e)),
    }
}

/// Download bundle from manifest entry
#[tauri::command]
pub async fn download_from_manifest(
    manifest_entry: ManifestEntry,
    base_url: String,
    output_dir: String,
) -> Result<String, String> {
    let candidates = vec![
        format!("{}_{}", manifest_entry.name, manifest_entry.hash),
        manifest_entry.hash.clone(),
        manifest_entry.name.clone(),
    ];

    // Use manifest URL if available, otherwise construct from base_url
    let download_url = if let Some(url) = manifest_entry.url {
        url
    } else {
        format!("{}{}", base_url, candidates[0])
    };

    println!(
        "[XML] Downloading {} from {}...",
        manifest_entry.name, download_url
    );

    let response = reqwest::get(&download_url)
        .await
        .map_err(|e| format!("Download failed: {}", e))?;

    if !response.status().is_success() {
        // Try candidates if direct URL failed
        for candidate in candidates {
            let url = format!("{}{}", base_url, candidate);
            println!("[XML] Trying {}...", url);

            match reqwest::get(&url).await {
                Ok(resp) if resp.status().is_success() => {
                    let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
                    let output_path = format!("{}/{}", output_dir, manifest_entry.name);
                    fs::write(&output_path, &bytes).map_err(|e| e.to_string())?;
                    println!("[XML] ✓ Downloaded {}", manifest_entry.name);
                    return Ok(output_path);
                }
                _ => continue,
            }
        }
        return Err(format!("Failed to download {}", manifest_entry.name));
    }

    let bytes = response.bytes().await.map_err(|e| e.to_string())?;
    let output_path = format!("{}/{}", output_dir, manifest_entry.name);
    fs::write(&output_path, &bytes).map_err(|e| e.to_string())?;
    println!("[XML] ✓ Downloaded {}", manifest_entry.name);

    Ok(output_path)
}

/// Check if UnityPy is installed and available
#[tauri::command]
pub async fn check_unitypy_installed() -> Result<bool, String> {
    println!("[XML] Checking UnityPy installation...");

    let python_exe = match python_manager::get_python_executable().await {
        Ok(exe) => exe,
        Err(_) => return Ok(false), // Python not available
    };

    python_manager::check_unitypy_installed(&python_exe).await
}

/// Ensure UnityPy is installed (auto-install if missing)
#[tauri::command]
pub async fn ensure_unitypy_installed() -> Result<(), String> {
    println!("[XML] Ensuring UnityPy is installed...");

    let python_exe = python_manager::get_python_executable().await?;

    if python_manager::check_unitypy_installed(&python_exe).await? {
        println!("[XML] ✓ UnityPy is already installed");
        return Ok(());
    }

    println!("[XML] UnityPy not found, installing...");
    python_manager::install_unitypy(&python_exe).await
}

/// Install UnityPy using pip (manual trigger)
#[tauri::command]
pub async fn install_unitypy() -> Result<String, String> {
    println!("[XML] Installing UnityPy...");

    let python_exe = python_manager::get_python_executable().await?;
    python_manager::install_unitypy(&python_exe).await?;

    Ok("UnityPy installed successfully".to_string())
}
