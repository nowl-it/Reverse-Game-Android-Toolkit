use std::path::{Path, PathBuf};

use serde_json::Value;
use unity_yaml_rust::Yaml;

pub fn check_os() -> String {
    let os = std::env::consts::OS;
    match os {
        "windows" => "win".into(),
        "linux" => "linux".into(),
        _ => "unknown".into(),
    }
}

/// Get path to AssetRipper binary
/// First checks custom tools directory (if provided), then user's default directory, then bundled binary
pub fn get_asset_ripper(custom_tools_dir: Option<String>) -> Option<String> {
    let binary_name = if cfg!(target_os = "windows") {
        "AssetRipper.GUI.Free.exe"
    } else {
        "AssetRipper.GUI.Free"
    };

    // Priority 1: Custom tools directory from user settings
    if let Some(custom_dir) = custom_tools_dir {
        let tool_path = PathBuf::from(custom_dir)
            .join("AssetRipper")
            .join(binary_name);
        if tool_path.exists() {
            return tool_path.to_str().map(|s| s.to_string());
        }
    }

    // Priority 2: Default tools directory (installed via dependency manager)
    let base_dir = dirs::data_local_dir()
        .map(|p| p.join("rg-toolkit").join("tools"))
        .or_else(|| std::env::current_dir().ok().map(|p| p.join("tools")));

    if let Some(tools_dir) = base_dir {
        let tool_path = tools_dir.join("AssetRipper").join(binary_name);
        if tool_path.exists() {
            return tool_path.to_str().map(|s| s.to_string());
        }
    }

    // Fallback to bundled binary in app directory
    let os = check_os();
    if os == "unknown" {
        return None;
    }

    let dir = format!(
        "{}/binaries/asset-ripper/{}-x64/AssetRipper{}",
        std::env::current_dir().unwrap().display(),
        os,
        if os == "win" { ".exe" } else { "" }
    );
    Some(dir)
}

/// Get path to apkeep binary
/// First checks custom tools directory (if provided), then user's default directory, then bundled binary
pub fn get_apkeep(custom_tools_dir: Option<String>) -> Option<PathBuf> {
    let binary_name = if cfg!(target_os = "windows") {
        "apkeep.exe"
    } else {
        "apkeep"
    };

    // Priority 1: Custom tools directory from user settings
    if let Some(custom_dir) = custom_tools_dir.clone() {
        let tool_path = PathBuf::from(custom_dir).join("apkeep").join(binary_name);
        println!("[apkeep] Checking custom directory: {:?}", tool_path);
        if tool_path.exists() {
            println!("[apkeep] Found in custom directory: {:?}", tool_path);
            return Some(tool_path);
        }
    }

    // Priority 2: Default tools directory (installed via dependency manager)
    let base_dir = dirs::data_local_dir()
        .map(|p| p.join("rg-toolkit").join("tools"))
        .or_else(|| std::env::current_dir().ok().map(|p| p.join("tools")));

    println!("[apkeep] Checking default directory: {:?}", base_dir);

    if let Some(tools_dir) = base_dir {
        let tool_path = tools_dir.join("apkeep").join(binary_name);
        if tool_path.exists() {
            println!("[apkeep] Found in default directory: {:?}", tool_path);
            return Some(tool_path);
        }
    }

    // Fallback to bundled binary in app directory
    let os = check_os();
    if os == "unknown" {
        return None;
    }

    let bundled_path = std::env::current_dir().ok()?.join(format!(
        "binaries/apkeep/{}-x64/apkeep{}",
        os,
        if os == "win" { ".exe" } else { "" }
    ));

    if bundled_path.exists() {
        Some(bundled_path)
    } else {
        None
    }
}

/// Get path to Il2CppDumper binary
/// First checks custom tools directory (if provided), then user's default directory
pub fn get_il2cpp_dumper(custom_tools_dir: Option<String>) -> Option<String> {
    let binary_name = if cfg!(target_os = "windows") {
        "Il2CppDumper.exe"
    } else {
        "il2cpp-dumper" // Wrapper script on Unix
    };

    // Priority 1: Custom tools directory from user settings
    if let Some(custom_dir) = custom_tools_dir {
        let tool_path = PathBuf::from(custom_dir)
            .join("Il2CppDumper")
            .join(binary_name);
        if tool_path.exists() {
            return tool_path.to_str().map(|s| s.to_string());
        }
    }

    // Priority 2: Default tools directory (installed via dependency manager)
    let base_dir = dirs::data_local_dir()
        .map(|p| p.join("rg-toolkit").join("tools"))
        .or_else(|| std::env::current_dir().ok().map(|p| p.join("tools")));

    if let Some(tools_dir) = base_dir {
        let tool_path = tools_dir.join("Il2CppDumper").join(binary_name);
        if tool_path.exists() {
            return tool_path.to_str().map(|s| s.to_string());
        }
    }

    None
}

#[tauri::command]
pub async fn get_app_versions(
    app_name: String,
    tools_directory: Option<String>,
) -> Result<Vec<String>, String> {
    use std::process::Command;

    println!("[Versions] Getting versions for app: {}", app_name);
    println!("[Versions] Tools directory: {:?}", tools_directory);

    // Get apkeep binary path (from tools directory or bundled)
    let apkeep_path = get_apkeep(tools_directory).ok_or("apkeep binary not found")?;

    // Build apkeep command to list versions
    let mut cmd = Command::new(&apkeep_path);
    cmd.arg("-a").arg(&app_name).arg("-l");

    println!("[Versions] Executing command: {:?}", cmd);

    // Execute apkeep command without timeout
    let versions_future = tokio::task::spawn_blocking(move || {
        cmd.output()
            .map_err(|e| format!("Failed to execute apkeep: {}", e))
            .and_then(|output| {
                if output.status.success() {
                    let stdout = String::from_utf8_lossy(&output.stdout);
                    println!("[Versions] Command output: {}", stdout);

                    // Parse versions from output - join all lines and extract versions
                    let full_text = stdout.replace('\n', " ");
                    let versions: Vec<String> = if let Some(start) = full_text.find("| ") {
                        let versions_part = &full_text[start + 2..]; // Remove "| "
                        versions_part
                            .split(", ")
                            .map(|v| v.trim().to_string())
                            .filter(|v| {
                                !v.is_empty()
                                    && v.chars().any(|c| c.is_numeric())
                                    && !v.contains("Versions")
                                    && !v.contains("available")
                            })
                            .collect()
                    } else {
                        Vec::new()
                    };

                    println!("[Versions] Found {} versions", versions.len());
                    Ok(versions)
                } else {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    let stdout = String::from_utf8_lossy(&output.stdout);
                    println!(
                        "[Versions] Command failed. Stdout: {}, Stderr: {}",
                        stdout, stderr
                    );
                    Err(format!("Failed to get versions: {}", stderr))
                }
            })
    });

    match versions_future.await {
        Ok(Ok(versions)) => {
            println!("[Versions] Successfully got {} versions", versions.len());
            Ok(versions)
        }
        Ok(Err(e)) => {
            println!("[Versions] Error: {}", e);
            Err(e)
        }
        Err(e) => {
            println!("[Versions] Task join error: {}", e);
            Err(format!("Task execution failed: {}", e))
        }
    }
}

#[tauri::command]
pub async fn download_app(
    app_handle: tauri::AppHandle,
    app_name: String,
    version: Option<String>,
    out_path: String,
    _tools_directory: Option<String>,
) -> Result<bool, String> {
    download_app_apkpure(app_handle, app_name, version, out_path).await
}

#[tauri::command]
pub async fn download_app_apkpure(
    app_handle: tauri::AppHandle,
    app_name: String,
    version: Option<String>,
    out_path: String,
) -> Result<bool, String> {
    use reqwest::header::{HeaderMap, HeaderValue, USER_AGENT};
    use tauri::Emitter;

    println!(
        "[APKPure] Starting download for app: {}, version: {:?}, path: {}",
        app_name, version, out_path
    );

    // Emit starting event
    let _ = app_handle.emit(
        "download-progress",
        serde_json::json!({
            "stage": "starting",
            "progress": 0,
            "message": "Preparing download..."
        }),
    );

    // Validate output path
    let out_path_buf = std::path::PathBuf::from(&out_path);

    // Determine output directory
    let output_dir = if out_path_buf.is_dir() {
        // If it's a directory, use it directly
        out_path_buf.clone()
    } else if let Some(parent) = out_path_buf.parent() {
        // If it's a file path, use parent directory
        if !parent.exists() {
            return Err(format!(
                "Output directory does not exist: {}",
                parent.display()
            ));
        }
        parent.to_path_buf()
    } else {
        return Err("Invalid output path".to_string());
    };

    if !output_dir.exists() {
        return Err(format!(
            "Output directory does not exist: {}",
            output_dir.display()
        ));
    }

    // Default architecture
    let arch = "arm64-v8a";
    let arch_header = "arm64-v8a,armeabi-v7a,armeabi,x86,x86_64";

    let _ = app_handle.emit(
        "download-progress",
        serde_json::json!({
            "stage": "fetching",
            "progress": 5,
            "message": "Fetching app info from APKPure..."
        }),
    );

    // Build API request
    let api_url = format!(
        "https://api.pureapk.com/m/v3/cms/app_version?hl=en-US&package_name={}",
        app_name
    );

    let mut headers = HeaderMap::new();
    headers.insert("x-cv", HeaderValue::from_static("3172501"));
    headers.insert("x-sv", HeaderValue::from_static("29"));
    headers.insert("x-abis", HeaderValue::from_str(arch_header).unwrap());
    headers.insert("x-gp", HeaderValue::from_static("1"));
    headers.insert(
        USER_AGENT,
        HeaderValue::from_static("Mozilla/5.0 (Linux; Android 10) AppleWebKit/537.36"),
    );

    let client = reqwest::Client::new();
    let response = client
        .get(&api_url)
        .headers(headers)
        .send()
        .await
        .map_err(|e| format!("Failed to fetch app info: {}", e))?;

    if !response.status().is_success() {
        return Err(format!("API returned error: {}", response.status()));
    }

    let body_bytes = response
        .bytes()
        .await
        .map_err(|e| format!("Failed to read response: {}", e))?;

    // Extract strings from binary protobuf response
    let body_text = extract_strings_from_bytes(&body_bytes);

    println!(
        "[APKPure] Extracted {} chars from response",
        body_text.len()
    );

    let _ = app_handle.emit(
        "download-progress",
        serde_json::json!({
            "stage": "analyzing",
            "progress": 15,
            "message": "Analyzing download URLs..."
        }),
    );

    // Find XAPK URLs first, fallback to APK
    let xapk_regex = regex::Regex::new(r"https://download\.pureapk\.com/b/XAPK/[^\s]+")
        .map_err(|e| format!("Regex error: {}", e))?;
    let apk_regex = regex::Regex::new(r"https://download\.pureapk\.com/b/APK/[^\s]+")
        .map_err(|e| format!("Regex error: {}", e))?;

    let mut urls: Vec<String> = xapk_regex
        .find_iter(&body_text)
        .map(|m| m.as_str().trim_end_matches('R').to_string())
        .collect();

    let extension = if urls.is_empty() {
        urls = apk_regex
            .find_iter(&body_text)
            .map(|m| m.as_str().trim_end_matches('R').to_string())
            .collect();
        "apk"
    } else {
        "xapk"
    };

    if urls.is_empty() {
        return Err("Could not find any download URLs".to_string());
    }

    // Remove duplicates
    urls.sort();
    urls.dedup();

    println!(
        "[APKPure] Found {} candidate URLs ({})",
        urls.len(),
        extension
    );

    let _ = app_handle.emit(
        "download-progress",
        serde_json::json!({
            "stage": "selecting",
            "progress": 25,
            "message": format!("Checking {} URLs for architecture match...", urls.len())
        }),
    );

    // Select best URL based on architecture
    let arch_config_string = format!("config.{}.apk", arch.replace('-', "_"));
    let mut selected_url: Option<String> = None;

    for (idx, url) in urls.iter().enumerate() {
        println!("[APKPure] Checking URL {}/{}...", idx + 1, urls.len());

        if extension == "apk" {
            // For APK, just use the first one
            selected_url = Some(url.clone());
            println!("[APKPure] Selected (APK, no arch check needed)");
            break;
        }

        // For XAPK, check architecture in ZIP tail
        match check_xapk_architecture(&client, url, &arch_config_string).await {
            Ok(true) => {
                println!("[APKPure] Match found! ({})", arch_config_string);
                selected_url = Some(url.clone());
                break;
            }
            Ok(false) => {
                println!("[APKPure] Mismatch or no config found");
            }
            Err(e) => {
                println!("[APKPure] Check failed: {}", e);
            }
        }
    }

    let download_url = selected_url.unwrap_or_else(|| {
        println!("[APKPure] Warning: No architecture match, using first URL");
        urls[0].clone()
    });

    // Build output filename
    let output_file = if let Some(v) = &version {
        format!("{}@{}@{}.{}", app_name, v, arch, extension)
    } else {
        format!("{}@{}.{}", app_name, arch, extension)
    };

    let output_path = output_dir.join(&output_file);

    println!("[APKPure] Downloading to: {}", output_path.display());

    let _ = app_handle.emit(
        "download-progress",
        serde_json::json!({
            "stage": "downloading",
            "progress": 30,
            "message": format!("Downloading {}...", output_file)
        }),
    );

    // Check if file exists
    if output_path.exists() {
        println!("[APKPure] File already exists, skipping download");
        let _ = app_handle.emit(
            "download-progress",
            serde_json::json!({
                "stage": "complete",
                "progress": 100,
                "message": "File already exists"
            }),
        );
        return Ok(true);
    }

    // Download with progress
    download_with_progress(&app_handle, &client, &download_url, &output_path).await?;

    let _ = app_handle.emit(
        "download-progress",
        serde_json::json!({
            "stage": "complete",
            "progress": 100,
            "message": "Download completed successfully"
        }),
    );

    Ok(true)
}

/// Extract printable ASCII strings from binary data (like strings command)
fn extract_strings_from_bytes(data: &[u8]) -> String {
    let mut result = String::new();
    let mut current_string = String::new();

    for &byte in data {
        if byte >= 32 && byte <= 126 {
            // Printable ASCII
            current_string.push(byte as char);
        } else {
            // Non-printable, flush current string if long enough
            if current_string.len() >= 4 {
                result.push_str(&current_string);
                result.push(' ');
            }
            current_string.clear();
        }
    }

    // Flush remaining
    if current_string.len() >= 4 {
        result.push_str(&current_string);
    }

    result
}

/// Check if XAPK contains the correct architecture in its central directory
async fn check_xapk_architecture(
    client: &reqwest::Client,
    url: &str,
    arch_config: &str,
) -> Result<bool, String> {
    use reqwest::header::USER_AGENT;

    // Get file size first
    let head_response = client
        .get(url)
        .header("Range", "bytes=0-0")
        .header(
            USER_AGENT,
            "Mozilla/5.0 (Linux; Android 10) AppleWebKit/537.36",
        )
        .send()
        .await
        .map_err(|e| format!("Failed to get file size: {}", e))?;

    // Parse Content-Range header: "bytes 0-0/934950860"
    let content_range = head_response
        .headers()
        .get("Content-Range")
        .and_then(|v| v.to_str().ok())
        .ok_or("No Content-Range header")?;

    let file_size: u64 = content_range
        .split('/')
        .nth(1)
        .and_then(|s| s.parse().ok())
        .ok_or("Failed to parse file size")?;

    // Read last 64KB (where ZIP central directory typically is)
    let tail_size = 65536u64;
    let start_offset = if file_size > tail_size {
        file_size - tail_size
    } else {
        0
    };

    let range_header = format!("bytes={}-", start_offset);
    let tail_response = client
        .get(url)
        .header("Range", &range_header)
        .header(
            USER_AGENT,
            "Mozilla/5.0 (Linux; Android 10) AppleWebKit/537.36",
        )
        .send()
        .await
        .map_err(|e| format!("Failed to fetch tail: {}", e))?;

    let tail_bytes = tail_response
        .bytes()
        .await
        .map_err(|e| format!("Failed to read tail: {}", e))?;

    // Extract strings and check for config file
    let tail_text = extract_strings_from_bytes(&tail_bytes);

    Ok(tail_text.contains(arch_config))
}

/// Download file with progress tracking
async fn download_with_progress(
    app_handle: &tauri::AppHandle,
    client: &reqwest::Client,
    url: &str,
    output_path: &std::path::Path,
) -> Result<(), String> {
    use futures_util::StreamExt;
    use reqwest::header::USER_AGENT;
    use tauri::Emitter;
    use tokio::io::AsyncWriteExt;

    let response = client
        .get(url)
        .header(
            USER_AGENT,
            "Mozilla/5.0 (Linux; Android 10) AppleWebKit/537.36",
        )
        .send()
        .await
        .map_err(|e| format!("Failed to start download: {}", e))?;

    let total_size = response.content_length().unwrap_or(0);
    println!("[APKPure] Total size: {} bytes", total_size);

    let mut file = tokio::fs::File::create(output_path)
        .await
        .map_err(|e| format!("Failed to create file: {}", e))?;

    let mut stream = response.bytes_stream();
    let mut downloaded: u64 = 0;
    let mut last_reported_progress = 30u32;

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("Download error: {}", e))?;

        file.write_all(&chunk)
            .await
            .map_err(|e| format!("Failed to write to file: {}", e))?;

        downloaded += chunk.len() as u64;

        // Calculate progress (30-95% range for download)
        let progress = if total_size > 0 {
            30 + ((downloaded as f64 / total_size as f64) * 65.0) as u32
        } else {
            last_reported_progress + 1
        };

        // Only emit if progress changed significantly
        if progress != last_reported_progress {
            last_reported_progress = progress;
            let downloaded_mb = downloaded as f64 / 1_048_576.0;
            let total_mb = total_size as f64 / 1_048_576.0;

            let _ = app_handle.emit(
                "download-progress",
                serde_json::json!({
                    "stage": "downloading",
                    "progress": progress,
                    "message": format!("Downloading... {:.2} / {:.2} MiB", downloaded_mb, total_mb),
                    "downloaded": format!("{:.2} MiB", downloaded_mb),
                    "total": format!("{:.2} MiB", total_mb)
                }),
            );
        }
    }

    file.flush()
        .await
        .map_err(|e| format!("Failed to flush file: {}", e))?;

    println!("[APKPure] Download complete");
    Ok(())
}

#[tauri::command]
pub async fn run_il2cpp_dumper(
    app_handle: tauri::AppHandle,
    executable: String,
    metadata: String,
    output: String,
    tools_directory: Option<String>,
) -> Result<(), String> {
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;
    use tauri::Emitter;

    println!("[IL2CPP] Starting IL2CPP Dumper");
    println!("[IL2CPP] Executable: {}", executable);
    println!("[IL2CPP] Metadata: {}", metadata);
    println!("[IL2CPP] Output: {}", output);

    // Get IL2CPP Dumper binary path
    let il2cpp_path = get_il2cpp_dumper(tools_directory).ok_or("Il2CppDumper binary not found")?;

    println!("[IL2CPP] Using Il2CppDumper at: {}", il2cpp_path);

    // Verify executable exists
    if !std::path::Path::new(&il2cpp_path).exists() {
        return Err(format!(
            "Il2CppDumper executable not found at: {}",
            il2cpp_path
        ));
    }

    // Verify input files exist
    if !std::path::Path::new(&executable).exists() {
        return Err(format!("Executable file not found: {}", executable));
    }
    if !std::path::Path::new(&metadata).exists() {
        return Err(format!("Metadata file not found: {}", metadata));
    }

    // Create output directory if not exists
    let output_path = std::path::Path::new(&output);
    if !output_path.exists() {
        std::fs::create_dir_all(output_path)
            .map_err(|e| format!("Failed to create output directory: {}", e))?;
    }

    // Build command
    let mut command = std::process::Command::new(&il2cpp_path);
    command
        .arg(&executable)
        .arg(&metadata)
        .arg(&output)
        .stdin(Stdio::null()) // Prevent interactive prompts
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    println!("[IL2CPP] Command: {:?}", command);

    // Spawn command and capture output
    let mut child = command
        .spawn()
        .map_err(|e| format!("Failed to start Il2CppDumper: {}", e))?;

    // Emit logs from stdout
    if let Some(stdout) = child.stdout.take() {
        let reader = BufReader::new(stdout);
        let handle = app_handle.clone();
        tokio::spawn(async move {
            for line in reader.lines() {
                if let Ok(line) = line {
                    println!("[IL2CPP] {}", line);
                    let _ = handle.emit(
                        "il2cpp-log",
                        serde_json::json!({
                            "log": line
                        }),
                    );
                }
            }
        });
    }

    // Emit logs from stderr
    if let Some(stderr) = child.stderr.take() {
        let reader = BufReader::new(stderr);
        let handle = app_handle.clone();
        tokio::spawn(async move {
            for line in reader.lines() {
                if let Ok(line) = line {
                    println!("[IL2CPP:stderr] {}", line);
                    let _ = handle.emit(
                        "il2cpp-log",
                        serde_json::json!({
                            "log": line
                        }),
                    );
                }
            }
        });
    }

    let status = child
        .wait()
        .map_err(|e| format!("Failed to wait for Il2CppDumper: {}", e))?;

    // Check if output files were created (Il2CppDumper may exit with error after successful dump
    // due to Console.ReadKey() call when stdin is redirected)
    let dump_cs = output_path.join("dump.cs");
    let script_json = output_path.join("script.json");

    let dump_successful = dump_cs.exists() || script_json.exists();

    if !dump_successful && !status.success() {
        return Err(format!(
            "Il2CppDumper failed with status: {} (no output files found)",
            status
        ));
    }

    println!("[IL2CPP] Dump completed successfully");
    Ok(())
}

#[derive(serde::Serialize)]
pub struct Il2CppFiles {
    executable: String,
    metadata: String,
}

#[tauri::command]
pub async fn extract_il2cpp_files_from_xapk(xapk_path: String) -> Result<Il2CppFiles, String> {
    use std::fs::{self, File};
    use std::io::BufReader;
    use zip::ZipArchive;

    println!(
        "[IL2CPP Extract] Starting extraction from XAPK: {}",
        xapk_path
    );

    let xapk_file = File::open(&xapk_path).map_err(|e| format!("Failed to open XAPK: {}", e))?;

    let mut xapk_archive = ZipArchive::new(BufReader::new(xapk_file))
        .map_err(|e| format!("Failed to read XAPK archive: {}", e))?;

    // Create temp directory for extraction
    let temp_dir = std::env::temp_dir().join(format!(
        "il2cpp_extract_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
    ));
    fs::create_dir_all(&temp_dir).map_err(|e| format!("Failed to create temp directory: {}", e))?;

    println!("[IL2CPP Extract] Temp directory: {:?}", temp_dir);

    // Find and extract config.arm64-v8a.apk and base_assets.apk
    let mut config_apk_path: Option<std::path::PathBuf> = None;
    let mut base_assets_path: Option<std::path::PathBuf> = None;

    for i in 0..xapk_archive.len() {
        let mut file = xapk_archive
            .by_index(i)
            .map_err(|e| format!("Failed to read file in XAPK: {}", e))?;

        let file_name = file.name().to_string();

        if file_name == "config.arm64-v8a.apk" || file_name.contains("config.arm64_v8a") {
            let output_path = temp_dir.join("config.arm64-v8a.apk");
            let mut output = File::create(&output_path)
                .map_err(|e| format!("Failed to create config APK: {}", e))?;
            std::io::copy(&mut file, &mut output)
                .map_err(|e| format!("Failed to extract config APK: {}", e))?;
            config_apk_path = Some(output_path);
            println!("[IL2CPP Extract] Found config APK: {}", file_name);
        } else if file_name == "base_assets.apk" || file_name.contains("base_assets") {
            let output_path = temp_dir.join("base_assets.apk");
            let mut output = File::create(&output_path)
                .map_err(|e| format!("Failed to create base_assets APK: {}", e))?;
            std::io::copy(&mut file, &mut output)
                .map_err(|e| format!("Failed to extract base_assets APK: {}", e))?;
            base_assets_path = Some(output_path);
            println!("[IL2CPP Extract] Found base_assets APK: {}", file_name);
        }
    }

    let config_apk = config_apk_path.ok_or("config.arm64-v8a.apk not found in XAPK")?;
    let base_assets = base_assets_path.ok_or("base_assets.apk not found in XAPK")?;

    // Extract libil2cpp.so from config APK
    println!("[IL2CPP Extract] Extracting libil2cpp.so from config APK");
    let config_file =
        File::open(&config_apk).map_err(|e| format!("Failed to open config APK: {}", e))?;
    let mut config_archive = ZipArchive::new(BufReader::new(config_file))
        .map_err(|e| format!("Failed to read config APK archive: {}", e))?;

    let mut libil2cpp_path: Option<std::path::PathBuf> = None;
    for i in 0..config_archive.len() {
        let mut file = config_archive
            .by_index(i)
            .map_err(|e| format!("Failed to read file in config APK: {}", e))?;

        let file_name = file.name().to_string();

        if file_name == "lib/arm64-v8a/libil2cpp.so" {
            let output_path = temp_dir.join("libil2cpp.so");
            let mut output = File::create(&output_path)
                .map_err(|e| format!("Failed to create libil2cpp.so: {}", e))?;
            std::io::copy(&mut file, &mut output)
                .map_err(|e| format!("Failed to extract libil2cpp.so: {}", e))?;
            libil2cpp_path = Some(output_path);
            println!("[IL2CPP Extract] Extracted libil2cpp.so");
            break;
        }
    }

    let executable = libil2cpp_path
        .ok_or("libil2cpp.so not found in config APK at lib/arm64-v8a/")?
        .to_string_lossy()
        .to_string();

    // Extract global-metadata.dat from base_assets APK
    println!("[IL2CPP Extract] Extracting global-metadata.dat from base_assets APK");
    let base_file =
        File::open(&base_assets).map_err(|e| format!("Failed to open base_assets APK: {}", e))?;
    let mut base_archive = ZipArchive::new(BufReader::new(base_file))
        .map_err(|e| format!("Failed to read base_assets APK archive: {}", e))?;

    let mut metadata_path: Option<std::path::PathBuf> = None;
    for i in 0..base_archive.len() {
        let mut file = base_archive
            .by_index(i)
            .map_err(|e| format!("Failed to read file in base_assets APK: {}", e))?;

        let file_name = file.name().to_string();

        if file_name == "assets/bin/Data/Managed/Metadata/global-metadata.dat" {
            let output_path = temp_dir.join("global-metadata.dat");
            let mut output = File::create(&output_path)
                .map_err(|e| format!("Failed to create global-metadata.dat: {}", e))?;
            std::io::copy(&mut file, &mut output)
                .map_err(|e| format!("Failed to extract global-metadata.dat: {}", e))?;
            metadata_path = Some(output_path);
            println!("[IL2CPP Extract] Extracted global-metadata.dat");
            break;
        }
    }

    let metadata = metadata_path
        .ok_or(
            "global-metadata.dat not found in base_assets APK at assets/bin/Data/Managed/Metadata/",
        )?
        .to_string_lossy()
        .to_string();

    println!("[IL2CPP Extract] Extraction complete");
    println!("[IL2CPP Extract] Executable: {}", executable);
    println!("[IL2CPP Extract] Metadata: {}", metadata);

    Ok(Il2CppFiles {
        executable,
        metadata,
    })
}

#[tauri::command]
pub fn check_asset_ripper(tools_directory: Option<String>) -> bool {
    if let Some(path) = get_asset_ripper(tools_directory) {
        if Path::new(&path).exists() {
            let execute = std::process::Command::new(&path)
                .arg("--help")
                .spawn()
                .is_ok();
            if execute {
                return true;
            }
            return false;
        }
    }
    false
}

#[tauri::command]
pub fn check_apkeep(tools_directory: Option<String>) -> bool {
    if let Some(apkeep_path) = get_apkeep(tools_directory) {
        let execute = std::process::Command::new(&apkeep_path)
            .arg("--version")
            .output()
            .is_ok();
        return execute;
    }
    false
}

#[derive(serde::Serialize)]
pub struct ToolCheckResult {
    pub name: String,
    pub available: bool,
    pub path: Option<String>,
    pub version: Option<String>,
    pub required: bool,
}

/// DEPRECATED: Use `check_dependencies` from dependency_manager instead.
/// This function uses hardcoded paths and doesn't respect user's tools directory setting.
#[tauri::command]
pub async fn check_all_tools(
    tools_directory: Option<String>,
) -> Result<Vec<ToolCheckResult>, String> {
    let mut results = Vec::new();

    // Check AssetRipper
    let asset_ripper_path = get_asset_ripper(tools_directory.clone());
    let asset_ripper_available = check_asset_ripper(tools_directory.clone());
    let asset_ripper_version = if asset_ripper_available {
        asset_ripper_path.as_ref().and_then(|path| {
            std::process::Command::new(path)
                .arg("--version")
                .output()
                .ok()
                .and_then(|output| {
                    String::from_utf8(output.stdout)
                        .ok()
                        .map(|s| s.trim().to_string())
                })
        })
    } else {
        None
    };

    results.push(ToolCheckResult {
        name: "AssetRipper".to_string(),
        available: asset_ripper_available,
        path: asset_ripper_path,
        version: asset_ripper_version,
        required: true,
    });

    // Check apkeep
    let apkeep_path = get_apkeep(tools_directory.clone());
    let apkeep_available = check_apkeep(tools_directory);
    let apkeep_version = if apkeep_available {
        apkeep_path.as_ref().and_then(|path| {
            std::process::Command::new(path)
                .arg("--version")
                .output()
                .ok()
                .and_then(|output| {
                    String::from_utf8(output.stdout)
                        .ok()
                        .map(|s| s.trim().to_string())
                })
        })
    } else {
        None
    };

    results.push(ToolCheckResult {
        name: "apkeep".to_string(),
        available: apkeep_available,
        path: apkeep_path.and_then(|p| p.to_str().map(|s| s.to_string())),
        version: apkeep_version,
        required: true,
    });

    Ok(results)
}

#[tauri::command]
pub fn check_is_directory(path: String) -> bool {
    Path::new(&path).is_dir()
}

#[tauri::command]
pub fn read_directory(path: String) -> Result<Vec<String>, String> {
    use std::fs;

    match fs::read_dir(&path) {
        Ok(entries) => {
            let mut result = Vec::new();
            for entry in entries {
                match entry {
                    Ok(entry) => {
                        if let Some(name) = entry.file_name().to_str() {
                            result.push(name.to_string());
                        }
                    }
                    Err(e) => return Err(format!("Error reading entry: {}", e)),
                }
            }
            Ok(result)
        }
        Err(e) => Err(format!("Error reading directory {}: {}", path, e)),
    }
}

fn is_image_extension(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "bmp" | "tga"
    )
}

fn collect_image_files(root: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    if !root.exists() {
        return Err(format!("Root path does not exist: {:?}", root));
    }

    let entries = std::fs::read_dir(root)
        .map_err(|e| format!("Failed to read directory {:?}: {}", root, e))?;

    for entry in entries {
        let entry =
            entry.map_err(|e| format!("Failed to read directory entry in {:?}: {}", root, e))?;
        let path = entry.path();

        if path.is_dir() {
            collect_image_files(&path, files)?;
        } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            if is_image_extension(ext) {
                files.push(path);
            }
        }
    }

    Ok(())
}

#[tauri::command]
pub async fn export_all_images(
    project_root: String,
    output_dir: String,
) -> Result<Vec<String>, String> {
    use std::fs;

    println!(
        "[ExportAll] Starting export of all images from project: {} to {}",
        project_root, output_dir
    );

    let project_root_path = PathBuf::from(&project_root);
    if !project_root_path.exists() {
        return Err(format!("Project root does not exist: {}", project_root));
    }

    let assets_root = project_root_path.join("Assets");
    if !assets_root.exists() {
        return Err(format!(
            "Assets directory not found under project root: {:?}",
            assets_root
        ));
    }

    let mut image_files = Vec::new();
    collect_image_files(&assets_root, &mut image_files)?;

    if image_files.is_empty() {
        println!("[ExportAll] No image files found in project");
        return Ok(Vec::new());
    }

    // Ensure output directory exists
    let output_root = PathBuf::from(&output_dir);
    fs::create_dir_all(&output_root)
        .map_err(|e| format!("Failed to create output directory {}: {}", output_dir, e))?;

    let mut exported_paths = Vec::new();

    for image_path in image_files {
        // Compute relative path from project root to preserve folder structure
        let rel_path = image_path
            .strip_prefix(&project_root_path)
            .unwrap_or(&image_path);

        let target_path = output_root.join(rel_path);

        if let Some(parent) = target_path.parent() {
            if !parent.exists() {
                fs::create_dir_all(parent).map_err(|e| {
                    format!("Failed to create target directory {:?}: {}", parent, e)
                })?;
            }
        }

        match fs::copy(&image_path, &target_path) {
            Ok(_) => {
                println!(
                    "[ExportAll] Exported image: {} -> {}",
                    image_path.display(),
                    target_path.display()
                );
                exported_paths.push(target_path.display().to_string());
            }
            Err(e) => {
                println!(
                    "[ExportAll] Failed to copy image {} -> {}: {}",
                    image_path.display(),
                    target_path.display(),
                    e
                );
            }
        }
    }

    println!(
        "[ExportAll] Completed export. Exported {} image files",
        exported_paths.len()
    );

    Ok(exported_paths)
}

#[tauri::command]
pub fn read_file_as_bytes(path: String) -> Result<Vec<u8>, String> {
    use std::fs;

    fs::read(&path).map_err(|e| format!("Error reading file {}: {}", path, e))
}

#[tauri::command]
pub fn read_text_file(path: String) -> Result<String, String> {
    use std::fs;

    fs::read_to_string(&path).map_err(|e| format!("Error reading text file {}: {}", path, e))
}

#[tauri::command]
pub fn write_text_file(path: String, content: String) -> Result<(), String> {
    use std::fs;

    fs::write(&path, &content).map_err(|e| format!("Error writing text file {}: {}", path, e))
}

#[tauri::command]
pub fn crop_image_from_bytes(
    image_bytes: Vec<u8>,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    use image::{ImageBuffer, ImageFormat, RgbaImage};
    use std::io::Cursor;

    println!(
        "[Crop] Input - x:{}, unity_y:{}, width:{}, height:{}",
        x, y, width, height
    );

    // Load image from bytes with high quality
    let img = image::load_from_memory(&image_bytes)
        .map_err(|e| format!("Failed to load image: {}", e))?;

    // Convert to RGBA with 8-bit per channel for maximum quality
    let rgba_img = img.to_rgba8();

    // Get image dimensions
    let (img_width, img_height) = rgba_img.dimensions();

    // Validate crop region bounds
    if x >= img_width || y >= img_height || width == 0 || height == 0 {
        return Err(format!(
            "Invalid crop region: x:{}, y:{}, width:{}, height:{} for image ({}x{})",
            x, y, width, height, img_width, img_height
        ));
    }

    if y.checked_add(height).map_or(true, |sum| sum > img_height) {
        return Err(format!(
            "Crop region exceeds image height: y:{} + height:{} > img_height:{}",
            y, height, img_height
        ));
    }

    // Convert Unity Y coordinate (bottom-up) to image Y coordinate (top-down)
    // Unity Y starts from bottom, image Y starts from top
    // Since we've already checked that y + height <= img_height, this subtraction is safe
    let image_y = img_height - y - height;

    println!(
        "[Crop] Image dimensions: {}x{}, converted image_y: {}",
        img_width, img_height, image_y
    );

    // Check bounds with converted coordinates (we've already checked basic bounds above)
    // This is a secondary check for the converted image_y coordinate
    if x + width > img_width {
        return Err(format!(
            "Crop width exceeds image bounds: x:{} + width:{} = {} > img_width:{}",
            x,
            width,
            x + width,
            img_width
        ));
    }

    // Since image_y is calculated as img_height - y - height and we've verified
    // that y + height <= img_height, image_y should be >= 0 and valid
    // But let's add a safety check anyway
    if image_y + height > img_height {
        return Err(format!(
            "Internal error: converted crop bounds exceed image height. image_y:{} + height:{} = {} > img_height:{}",
            image_y, height, image_y + height, img_height
        ));
    }

    // Create new image for cropped area with high quality
    let mut cropped: RgbaImage = ImageBuffer::new(width, height);

    // Copy pixels using converted Y coordinate with exact pixel copying
    // This preserves the original pixel values without any interpolation
    for py in 0..height {
        for px in 0..width {
            let pixel = rgba_img.get_pixel(x + px, image_y + py);
            cropped.put_pixel(px, py, *pixel);
        }
    }

    // Convert to high-quality PNG bytes
    let mut png_bytes = Vec::new();
    {
        let mut cursor = Cursor::new(&mut png_bytes);

        // Use high-quality PNG encoding
        cropped
            .write_to(&mut cursor, ImageFormat::Png)
            .map_err(|e| format!("Failed to encode high-quality PNG: {}", e))?;
    }

    println!(
        "[Crop] Successfully created high-quality cropped image: {}x{}, size: {} bytes",
        width,
        height,
        png_bytes.len()
    );

    Ok(png_bytes)
}

#[tauri::command]
pub fn optimize_image_bytes(image_bytes: Vec<u8>) -> Result<Vec<u8>, String> {
    use image::ImageFormat;
    use std::io::Cursor;

    println!(
        "[Optimize] Optimizing image, input size: {} bytes",
        image_bytes.len()
    );

    // Load image from bytes
    let img = image::load_from_memory(&image_bytes)
        .map_err(|e| format!("Failed to load image: {}", e))?;

    // Convert to RGBA8 for consistent high quality
    let rgba_img = img.to_rgba8();
    let (width, height) = rgba_img.dimensions();

    println!("[Optimize] Image dimensions: {}x{}", width, height);

    // Convert to high-quality PNG bytes
    let mut png_bytes = Vec::new();
    {
        let mut cursor = Cursor::new(&mut png_bytes);

        // Use high-quality PNG encoding
        rgba_img
            .write_to(&mut cursor, ImageFormat::Png)
            .map_err(|e| format!("Failed to encode high-quality PNG: {}", e))?;
    }

    println!(
        "[Optimize] Successfully optimized image: {}x{}, input: {} bytes -> output: {} bytes",
        width,
        height,
        image_bytes.len(),
        png_bytes.len()
    );

    Ok(png_bytes)
}

#[tauri::command]
pub fn parse_asset_file(asset_content: String) -> Result<AssetCropInfo, String> {
    // Parse Unity asset file to extract crop coordinates
    // This is a simplified parser - Unity asset files are complex

    println!(
        "[Asset] Parsing asset file, content length: {}",
        asset_content.len()
    );

    // Look for sprite data patterns
    let lines: Vec<&str> = asset_content.lines().collect();
    let mut x = 0u32;
    let mut y = 0u32;
    let mut width = 0u32;
    let mut height = 0u32;

    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim();

        // Look for rect data pattern
        if trimmed.contains("m_Rect:") || trimmed.contains("rect:") {
            println!("[Asset] Found rect pattern at line {}: {}", i, trimmed);

            // Try to find x, y, width, height in the next few lines
            for j in 1..10 {
                if i + j >= lines.len() {
                    break;
                }
                let next_line = lines[i + j].trim();

                if next_line.starts_with("x:") {
                    x = parse_float_from_line(next_line).unwrap_or(0.0) as u32;
                    println!("[Asset] Found x: {}", x);
                } else if next_line.starts_with("y:") {
                    y = parse_float_from_line(next_line).unwrap_or(0.0) as u32;
                    println!("[Asset] Found y: {}", y);
                } else if next_line.starts_with("width:") {
                    width = parse_float_from_line(next_line).unwrap_or(0.0) as u32;
                    println!("[Asset] Found width: {}", width);
                } else if next_line.starts_with("height:") {
                    height = parse_float_from_line(next_line).unwrap_or(0.0) as u32;
                    println!("[Asset] Found height: {}", height);
                    break; // Found all values
                }
            }
        }
    }

    if width == 0 || height == 0 {
        return Err("Could not parse sprite dimensions from asset file".to_string());
    }

    println!(
        "[Asset] Final parsed values - x:{}, y:{}, width:{}, height:{}",
        x, y, width, height
    );

    Ok(AssetCropInfo {
        x,
        y,
        width,
        height,
    })
}

// Helper function to parse float from a line like "x: 123.456"
fn parse_float_from_line(line: &str) -> Option<f32> {
    line.split(':').nth(1)?.trim().parse::<f32>().ok()
}

#[derive(serde::Serialize)]
pub struct AssetCropInfo {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[tauri::command]
pub async fn export_hero_avatar(
    base64_data: String,
    hero_name: String,
    output_dir: String,
) -> Result<String, String> {
    use base64::{engine::general_purpose, Engine as _};
    use std::fs;

    println!("[Export] Exporting hero avatar: {}", hero_name);

    // Parse base64 data (remove data:image/png;base64, prefix if present)
    let base64_clean = if base64_data.starts_with("data:image/png;base64,") {
        &base64_data[22..]
    } else {
        &base64_data
    };

    // Decode base64 to bytes
    let image_bytes = general_purpose::STANDARD
        .decode(base64_clean)
        .map_err(|e| format!("Failed to decode base64: {}", e))?;

    // Create output directory if it doesn't exist
    fs::create_dir_all(&output_dir)
        .map_err(|e| format!("Failed to create output directory: {}", e))?;

    // Generate filename (sanitize hero name for filesystem)
    let sanitized_name: String = hero_name
        .chars()
        .map(|c| match c {
            c if c.is_ascii_alphanumeric() || c == '-' || c == '_' => c,
            ' ' => '_',
            _ => '_',
        })
        .collect();

    let filename = format!("{}_avatar.png", sanitized_name);
    let output_path = format!("{}/{}", output_dir, filename);

    // Write image bytes to file
    fs::write(&output_path, image_bytes)
        .map_err(|e| format!("Failed to write image file: {}", e))?;

    println!("[Export] Successfully exported avatar to: {}", output_path);
    Ok(output_path)
}

#[tauri::command]
pub async fn export_hero_skin_image(
    base64_data: String,
    hero_name: String,
    skin_id: String,
    color_id: Option<String>,
    output_dir: String,
) -> Result<String, String> {
    use base64::{engine::general_purpose, Engine as _};
    use std::fs;

    let skin_info = if let Some(color) = color_id {
        format!("skin_{}_{}", skin_id, color)
    } else {
        format!("skin_{}", skin_id)
    };

    println!(
        "[Export] Exporting hero skin image: {} - {}",
        hero_name, skin_info
    );

    // Parse base64 data (remove data:image/png;base64, prefix if present)
    let base64_clean = if base64_data.starts_with("data:image/png;base64,") {
        &base64_data[22..]
    } else {
        &base64_data
    };

    // Decode base64 to bytes
    let image_bytes = general_purpose::STANDARD
        .decode(base64_clean)
        .map_err(|e| format!("Failed to decode base64: {}", e))?;

    // Create output directory if it doesn't exist
    fs::create_dir_all(&output_dir)
        .map_err(|e| format!("Failed to create output directory: {}", e))?;

    // Generate filename (sanitize hero name for filesystem)
    let sanitized_name: String = hero_name
        .chars()
        .map(|c| match c {
            c if c.is_ascii_alphanumeric() || c == '-' || c == '_' => c,
            ' ' => '_',
            _ => '_',
        })
        .collect();

    let filename = format!("{}_{}.png", sanitized_name, skin_info);
    let output_path = format!("{}/{}", output_dir, filename);

    // Write image bytes to file
    fs::write(&output_path, image_bytes)
        .map_err(|e| format!("Failed to write image file: {}", e))?;

    println!(
        "[Export] Successfully exported skin image to: {}",
        output_path
    );
    Ok(output_path)
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct BulkExportHero {
    pub id: String,
    pub name: String,
    pub avatar: Option<String>,
    pub skins: Option<Vec<BulkExportSkin>>,
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct BulkExportSkin {
    pub skin_id: String,
    pub color_id: Option<String>,
    pub image_data: String,
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct ExportProgress {
    pub current_hero: String,
    pub current_hero_index: usize,
    pub total_heroes: usize,
    pub current_item: String,
    pub current_item_index: usize,
    pub total_items: usize,
    pub completed: bool,
    pub error: Option<String>,
}

#[tauri::command]
pub async fn export_heroes_bulk(
    heroes: Vec<BulkExportHero>,
    output_dir: String,
    include_avatars: bool,
    include_skins: bool,
) -> Result<Vec<String>, String> {
    use base64::{engine::general_purpose, Engine as _};
    use std::fs;

    println!(
        "[Bulk Export] Starting bulk export for {} heroes to: {}",
        heroes.len(),
        output_dir
    );

    // Create main output directory
    fs::create_dir_all(&output_dir)
        .map_err(|e| format!("Failed to create output directory: {}", e))?;

    let mut exported_paths = Vec::new();
    let total_heroes = heroes.len();

    for (hero_index, hero) in heroes.iter().enumerate() {
        println!(
            "[Bulk Export] Processing hero {}/{}: {} ({})",
            hero_index + 1,
            total_heroes,
            hero.name,
            hero.id
        );

        // Sanitize hero name for filesystem
        let sanitized_name: String = hero
            .name
            .chars()
            .map(|c| match c {
                c if c.is_ascii_alphanumeric() || c == '-' || c == '_' => c,
                ' ' => '_',
                _ => '_',
            })
            .collect();

        // Create hero-specific directory
        let hero_dir = format!("{}/{}_{}", output_dir, sanitized_name, hero.id);
        fs::create_dir_all(&hero_dir)
            .map_err(|e| format!("Failed to create hero directory: {}", e))?;

        // Export avatar if requested and available
        if include_avatars {
            if let Some(avatar_data) = &hero.avatar {
                let base64_clean = if avatar_data.starts_with("data:image/png;base64,") {
                    &avatar_data[22..]
                } else {
                    avatar_data
                };

                match general_purpose::STANDARD.decode(base64_clean) {
                    Ok(image_bytes) => {
                        let avatar_filename = format!("{}_avatar.png", sanitized_name);
                        let avatar_path = format!("{}/{}", hero_dir, avatar_filename);

                        match fs::write(&avatar_path, image_bytes) {
                            Ok(_) => {
                                println!("[Bulk Export] Exported avatar: {}", avatar_path);
                                exported_paths.push(avatar_path);
                            }
                            Err(e) => {
                                println!(
                                    "[Bulk Export] Failed to write avatar for {}: {}",
                                    hero.name, e
                                );
                            }
                        }
                    }
                    Err(e) => {
                        println!(
                            "[Bulk Export] Failed to decode avatar for {}: {}",
                            hero.name, e
                        );
                    }
                }
            }
        }

        // Export skins if requested and available
        if include_skins {
            if let Some(skins) = &hero.skins {
                for skin in skins {
                    let base64_clean = if skin.image_data.starts_with("data:image/png;base64,") {
                        &skin.image_data[22..]
                    } else {
                        &skin.image_data
                    };

                    match general_purpose::STANDARD.decode(base64_clean) {
                        Ok(image_bytes) => {
                            let skin_info = if let Some(color) = &skin.color_id {
                                format!("skin_{}_{}", skin.skin_id, color)
                            } else {
                                format!("skin_{}", skin.skin_id)
                            };

                            let skin_filename = format!("{}_{}.png", sanitized_name, skin_info);
                            let skin_path = format!("{}/{}", hero_dir, skin_filename);

                            match fs::write(&skin_path, image_bytes) {
                                Ok(_) => {
                                    println!("[Bulk Export] Exported skin: {}", skin_path);
                                    exported_paths.push(skin_path);
                                }
                                Err(e) => {
                                    println!(
                                        "[Bulk Export] Failed to write skin for {}: {}",
                                        hero.name, e
                                    );
                                }
                            }
                        }
                        Err(e) => {
                            println!(
                                "[Bulk Export] Failed to decode skin for {}: {}",
                                hero.name, e
                            );
                        }
                    }
                }
            }
        }
    }

    println!(
        "[Bulk Export] Completed bulk export. Exported {} files",
        exported_paths.len()
    );

    Ok(exported_paths)
}

pub fn yaml_to_json(yaml: &Yaml) -> Result<Value, String> {
    match yaml {
        Yaml::Real(s) => s.parse::<f64>().map(Value::from).map_err(|e| e.to_string()),
        Yaml::Integer(i) => Ok(Value::from(*i)),
        Yaml::String(s) => Ok(Value::from(s.clone())),
        Yaml::Boolean(b) => Ok(Value::from(*b)),
        Yaml::Array(arr) => {
            let json_arr: Result<Vec<Value>, _> = arr.iter().map(yaml_to_json).collect();
            json_arr.map(Value::from)
        }
        Yaml::Hash(hash) => {
            let mut json_obj = serde_json::Map::new();
            for (key, value) in hash.iter() {
                let key_str = match key {
                    Yaml::String(s) => s.clone(),
                    _ => format!("{:?}", key),
                };
                json_obj.insert(key_str, yaml_to_json(value)?);
            }
            Ok(Value::Object(json_obj))
        }
        Yaml::Alias(_) => Err("YAML aliases not supported".to_string()),
        Yaml::Null => Ok(Value::Null),
        Yaml::BadValue => Err("Bad YAML value".to_string()),
        Yaml::Original(_) => Err("Original YAML value not supported".to_string()),
    }
}
