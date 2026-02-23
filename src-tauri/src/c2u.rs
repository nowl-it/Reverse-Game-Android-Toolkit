use crate::get_asset_ripper;
use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use zip::ZipArchive;

/// Filters AssetRipper log lines to show only important information
/// Returns true if the log line should be displayed to the user
fn should_display_log(line: &str) -> bool {
    let trimmed = line.trim();

    // Skip empty lines
    if trimmed.is_empty() {
        return false;
    }

    let lower = trimmed.to_lowercase();

    // Skip debug/trace prefixes
    if lower.starts_with("[debug]")
        || lower.starts_with("[trace]")
        || lower.starts_with("  ->")
        || lower.starts_with("    ")
    {
        return false;
    }

    // Skip pure file paths without context
    if trimmed.contains('/') || trimmed.contains('\\') {
        let has_context = lower.contains("processing")
            || lower.contains("exporting")
            || lower.contains("loading")
            || lower.contains("reading")
            || lower.contains("error")
            || lower.contains("warning")
            || lower.contains("failed");

        if !has_context {
            return false;
        }
    }

    // Skip lines that are mostly hex (GUIDs/IDs)
    if trimmed.len() > 20 {
        let hex_count = trimmed.chars().filter(|c| c.is_ascii_hexdigit()).count();
        if hex_count > trimmed.len() / 2 {
            return false;
        }
    }

    // INCLUDE: Progress indicators
    if lower.contains('%')
        || lower.contains("processing")
        || lower.contains("exporting")
        || lower.contains("loading")
        || lower.contains("reading")
    {
        return true;
    }

    // INCLUDE: Completion messages
    if lower.contains("completed")
        || lower.contains("finished")
        || lower.contains("done")
        || lower.contains("successfully")
    {
        return true;
    }

    // INCLUDE: Errors and warnings
    if lower.contains("error")
        || lower.contains("warning")
        || lower.contains("failed")
        || lower.contains("exception")
        || lower.contains("critical")
    {
        return true;
    }

    // INCLUDE: Summary statistics
    if (lower.contains("file") || lower.contains("asset") || lower.contains("texture") || lower.contains("mesh"))
        && trimmed.chars().any(|c| c.is_ascii_digit())
    {
        return true;
    }

    // INCLUDE: Version and time information
    if lower.contains("version")
        || lower.contains("unity")
        || lower.contains("time:")
        || lower.contains("duration:")
        || trimmed.ends_with("ms")
        || trimmed.ends_with('s')
    {
        return true;
    }

    // Default: filter out
    false
}

#[tauri::command]
pub async fn c2u(
    app_handle: tauri::AppHandle,
    app_path: String,
    out_path: String,
    tools_directory: Option<String>,
) -> Result<(), String> {
    #[cfg(unix)]
    {
        // Set file descriptor limit using ulimit command
        // This is more reliable than rlimit library for shell subprocesses
        println!("Setting file descriptor limit to 65535...");

        // Get current ulimit
        let current_limit = Command::new("sh")
            .arg("-c")
            .arg("ulimit -n")
            .output();

        if let Ok(output) = current_limit {
            let current = String::from_utf8_lossy(&output.stdout).trim().to_string();
            println!("Current ulimit -n: {}", current);
        }

        // Note: ulimit in a subprocess doesn't affect parent process
        // We need to set it for AssetRipper command specifically
        println!("File descriptor limit will be set when running AssetRipper");
    }

    let app_path = Path::new(&app_path).to_path_buf();
    let base_output_path = Path::new(&out_path).to_path_buf();

    // Kiểm tra file đầu vào
    if !app_path.exists() {
        return Err("File không tồn tại.".into());
    }

    // Kiểm tra thư mục đầu ra
    if !base_output_path.exists() {
        return Err("Thư mục lưu không tồn tại.".into());
    }

    // Trích xuất version từ tên file
    let file_name = app_path
        .file_stem()
        .ok_or("Không thể lấy tên file")?
        .to_string_lossy();

    let version = file_name
        .split('@')
        .nth(1)
        .ok_or("Tên file không đúng định dạng <app_id>@<version>.xapk")?;

    // Tạo thư mục output theo version

    // Tạo thư mục output theo version
    let output_path = base_output_path.join(version);
    if output_path.exists() {
        fs::remove_dir_all(&output_path)
            .map_err(|e| format!("Không thể xóa thư mục output cũ: {}", e))?;
    }
    fs::create_dir_all(&output_path).map_err(|e| format!("Không thể tạo thư mục output: {}", e))?;

    // Tạo thư mục tạm để xử lý
    let temp_dir = output_path.join("temp");
    fs::create_dir_all(&temp_dir)
        .map_err(|e: io::Error| format!("Không thể tạo thư mục tạm: {}", e))?;

    // Bước 1: Giải nén file XAPK
    println!("Đang giải nén file XAPK...");
    extract_zip(&app_path, &temp_dir)?;

    // Bước 2: Tìm và phân loại các file APK
    println!("Đang lọc các file cần thiết...");
    let mut base_assets_path: Option<PathBuf> = None;
    let mut config_apks: Vec<PathBuf> = Vec::new();
    let mut all_apks: Vec<PathBuf> = Vec::new();

    // Đọc tất cả files trong thư mục tạm
    let entries =
        fs::read_dir(&temp_dir).map_err(|e| format!("Không thể đọc thư mục tạm: {}", e))?;

    for entry in entries {
        let entry = entry.map_err(|e| format!("Lỗi đọc entry: {}", e))?;
        let file_path = entry.path();
        if !file_path.is_file() {
            continue;
        }

        let file_name = file_path.file_name().unwrap().to_string_lossy();
        println!("Tìm thấy file: {}", file_name);

        if file_name.ends_with(".apk") {
            all_apks.push(file_path.clone());

            if file_name == "base_assets.apk" {
                base_assets_path = Some(file_path);
            } else if file_name.starts_with("config.") && file_name.ends_with(".apk") {
                config_apks.push(file_path);
            }
        }
    }

    println!("Tìm thấy {} file APK", all_apks.len());
    for apk in &all_apks {
        println!("  - {}", apk.file_name().unwrap().to_string_lossy());
    }

    // Chỉ chấp nhận base_assets.apk - dừng nếu không tìm thấy
    let base_assets = if let Some(path) = base_assets_path {
        println!(
            "Tìm thấy file base_assets.apk: {}",
            path.file_name().unwrap().to_string_lossy()
        );
        path
    } else {
        return Err("Không tìm thấy file base_assets.apk. Chương trình dừng lại.".to_string());
    };

    // Xóa tất cả files khác
    let entries =
        fs::read_dir(&temp_dir).map_err(|e| format!("Không thể đọc thư mục tạm lần 2: {}", e))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("Lỗi đọc entry lần 2: {}", e))?;
        let file_path = entry.path();
        let file_name = file_path.file_name().unwrap().to_string_lossy();

        let should_keep = file_name == "base_assets.apk"
            || (file_name.starts_with("config.") && file_name.ends_with(".apk"));

        if !should_keep {
            if file_path.is_dir() {
                fs::remove_dir_all(&file_path)
                    .map_err(|e| format!("Không thể xóa thư mục {}: {}", file_name, e))?;
            } else {
                fs::remove_file(&file_path)
                    .map_err(|e| format!("Không thể xóa file {}: {}", file_name, e))?;
            }
        }
    }

    // Bước 3: Giải nén base_assets.apk
    println!("Đang giải nén base_assets.apk...");
    let base_assets_dir = temp_dir.join("base_assets");
    fs::create_dir_all(&base_assets_dir)
        .map_err(|e| format!("Không thể tạo thư mục base_assets: {}", e))?;
    extract_zip(&base_assets, &base_assets_dir)?;

    // Bước 4: Giải nén các config.*.apk và di chuyển lib folder
    for config_apk in config_apks {
        println!("Đang xử lý {:?}...", config_apk.file_name().unwrap());
        let config_dir = temp_dir.join("config_temp");

        // Tạo thư mục tạm cho config
        if config_dir.exists() {
            fs::remove_dir_all(&config_dir)
                .map_err(|e| format!("Không thể xóa config_temp: {}", e))?;
        }
        fs::create_dir_all(&config_dir).map_err(|e| format!("Không thể tạo config_temp: {}", e))?;

        // Giải nén config apk
        extract_zip(&config_apk, &config_dir)?;

        // Tìm và di chuyển thư mục lib
        let config_lib_dir = config_dir.join("lib");
        if config_lib_dir.exists() {
            let target_lib_dir = base_assets_dir.join("lib");

            // Nếu thư mục lib đã tồn tại trong base_assets, merge nội dung
            if target_lib_dir.exists() {
                merge_directories(&config_lib_dir, &target_lib_dir)?;
            } else {
                // Di chuyển toàn bộ thư mục lib
                copy_dir_recursive(&config_lib_dir, &target_lib_dir)?;
            }
        }

        // Xóa thư mục config tạm
        fs::remove_dir_all(&config_dir).map_err(|e| format!("Không thể xóa config_temp: {}", e))?;
    }

    // Bước 5: Xóa tất cả trừ folder base_assets
    let entries =
        fs::read_dir(&temp_dir).map_err(|e| format!("Không thể đọc thư mục tạm lần 3: {}", e))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("Lỗi đọc entry lần 3: {}", e))?;
        let file_path = entry.path();
        let file_name = file_path.file_name().unwrap().to_string_lossy();

        if file_name != "base_assets" {
            if file_path.is_dir() {
                fs::remove_dir_all(&file_path)
                    .map_err(|e| format!("Không thể xóa thư mục {}: {}", file_name, e))?;
            } else {
                fs::remove_file(&file_path)
                    .map_err(|e| format!("Không thể xóa file {}: {}", file_name, e))?;
            }
        }
    }

    // Bước 6: Chạy AssetRipper với base_assets làm input
    println!("Đang chạy AssetRipper...");
    let final_output_dir = output_path.join("_EXPORTED_");
    fs::create_dir_all(&final_output_dir)
        .map_err(|e| format!("Không thể tạo thư mục output cuối: {}", e))?;

    // Chạy AssetRipper với improved command execution
    let asset_ripper_path =
        get_asset_ripper(tools_directory).ok_or("AssetRipper không tìm thấy")?;

    // Verify AssetRipper executable exists
    if !std::path::Path::new(&asset_ripper_path).exists() {
        return Err(format!(
            "AssetRipper executable not found at: {}",
            asset_ripper_path
        ));
    }

    println!("Executing AssetRipper: {}", asset_ripper_path);
    println!("Input path: {:?}", base_assets_dir);
    println!("Output path: {:?}", final_output_dir);

    // Build command with ulimit wrapper on Unix systems
    #[cfg(unix)]
    let mut command = {
        // Wrap AssetRipper command with ulimit to increase file descriptor limit
        let shell_command = format!(
            "ulimit -n 65535 && {} --cli -i {} -o {} --mode Unity",
            asset_ripper_path,
            base_assets_dir.display(),
            final_output_dir.display()
        );

        println!("Shell command: {}", shell_command);

        let mut cmd = Command::new("sh");
        cmd.arg("-c").arg(shell_command);
        cmd
    };

    #[cfg(not(unix))]
    let mut command = {
        let mut cmd = Command::new(&asset_ripper_path);
        cmd.arg("--cli")
            .arg("-i")
            .arg(base_assets_dir.as_os_str())
            .arg("-o")
            .arg(final_output_dir.as_os_str())
            .arg("--mode")
            .arg("Unity");
        cmd
    };

    println!("Command: {:?}", command);

    // Spawn command and capture output
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to start AssetRipper: {}", e))?;

    // Emit logs from stdout
    if let Some(stdout) = child.stdout.take() {
        let reader = BufReader::new(stdout);
        let handle = app_handle.clone();
        tokio::spawn(async move {
            use tauri::Emitter;
            for line in reader.lines() {
                if let Ok(line) = line {
                    // Always print to console for debugging
                    println!("[AssetRipper] {}", line);

                    // Only emit to frontend if it passes the filter
                    if should_display_log(&line) {
                        let _ = handle.emit(
                            "assetripper-log",
                            serde_json::json!({
                                "log": line
                            }),
                        );
                    }
                }
            }
        });
    }

    // Emit logs from stderr
    if let Some(stderr) = child.stderr.take() {
        let reader = BufReader::new(stderr);
        let handle = app_handle.clone();
        tokio::spawn(async move {
            use tauri::Emitter;
            for line in reader.lines() {
                if let Ok(line) = line {
                    // Always print to console for debugging
                    println!("[AssetRipper:stderr] {}", line);

                    // Only emit to frontend if it passes the filter
                    if should_display_log(&line) {
                        let _ = handle.emit(
                            "assetripper-log",
                            serde_json::json!({
                                "log": line
                            }),
                        );
                    }
                }
            }
        });
    }

    let status = child
        .wait()
        .map_err(|e| format!("Failed to wait for AssetRipper: {}", e))?;

    if !status.success() {
        return Err(format!("AssetRipper failed with status: {}", status));
    }

    // Clean up all temp directories (non-fatal)
    println!("Cleaning up temporary files...");

    // Clean up main temp directory
    if temp_dir.exists() {
        if let Err(e) = fs::remove_dir_all(&temp_dir) {
            println!("Warning: Could not clean up temp directory: {}", e);
        } else {
            println!("Temp directory cleaned up successfully");
        }
    }

    // Move all contents from final_output_dir to output_path
    if final_output_dir.exists() {
        let entries = fs::read_dir(&final_output_dir)
            .map_err(|e| format!("Không thể đọc thư mục output cuối: {}", e))?;

        for entry in entries {
            let entry = entry.map_err(|e| format!("Lỗi đọc entry trong output: {}", e))?;
            let source_path = entry.path();
            let file_name = source_path.file_name().unwrap();
            let target_path = output_path.join(file_name);

            if source_path.is_dir() {
                copy_dir_recursive(&source_path, &target_path)?;
            } else {
                fs::copy(&source_path, &target_path)
                    .map_err(|e| format!("Không thể copy file từ output cuối: {}", e))?;
            }
        }

        // Remove the final_output_dir after moving contents
        if let Err(e) = fs::remove_dir_all(&final_output_dir) {
            println!("Warning: Could not clean up final output directory: {}", e);
        }
    }

    // Rename Plugins folder to Plugins~ to disable Unity from loading them
    println!("Checking for Plugins folder...");
    let exported_project = output_path.join("ExportedProject");
    if exported_project.exists() {
        let assets_dir = exported_project.join("Assets");
        if assets_dir.exists() {
            let plugins_dir = assets_dir.join("Plugins");
            if plugins_dir.exists() {
                let plugins_disabled = assets_dir.join("Plugins~");
                match fs::rename(&plugins_dir, &plugins_disabled) {
                    Ok(_) => println!("✓ Renamed 'Plugins' folder to 'Plugins~' (disabled)"),
                    Err(e) => println!("Warning: Could not rename Plugins folder: {}", e),
                }
            } else {
                println!("No Plugins folder found (skipping)");
            }
        }
    }

    println!("Hoàn thành! Kết quả được lưu tại: {:?}", output_path);
    Ok(())
}

// Hàm hỗ trợ giải nén ZIP/APK sử dụng ZipArchive (đa nền tảng)
fn extract_zip(zip_path: &Path, extract_to: &Path) -> Result<(), String> {
    let file = File::open(zip_path).map_err(|e| format!("Không thể mở file zip: {}", e))?;
    let reader = BufReader::new(file);
    let mut archive =
        ZipArchive::new(reader).map_err(|e| format!("Không thể đọc archive: {}", e))?;

    println!(
        "Extracting {} files from {:?}",
        archive.len(),
        zip_path.file_name().unwrap_or_default()
    );

    for i in 0..archive.len() {
        let mut file = archive
            .by_index(i)
            .map_err(|e| format!("Không thể truy cập file trong archive: {}", e))?;
        let outpath = match file.enclosed_name() {
            Some(path) => extract_to.join(path),
            None => {
                continue;
            }
        };

        if file.name().ends_with('/') {
            // Đây là thư mục
            fs::create_dir_all(&outpath).map_err(|e| format!("Không thể tạo thư mục: {}", e))?;
        } else {
            // Đây là file
            if let Some(p) = outpath.parent() {
                if !p.exists() {
                    fs::create_dir_all(p)
                        .map_err(|e| format!("Không thể tạo thư mục cha: {}", e))?;
                }
            }

            let mut outfile =
                File::create(&outpath).map_err(|e| format!("Không thể tạo file output: {}", e))?;
            io::copy(&mut file, &mut outfile).map_err(|e| format!("Không thể copy file: {}", e))?;
        }

        // Thiết lập permissions trên Unix
        #[cfg(unix)]
        {
            if let Some(mode) = file.unix_mode() {
                use std::os::unix::fs::PermissionsExt;

                fs::set_permissions(&outpath, fs::Permissions::from_mode(mode))
                    .map_err(|e| format!("Không thể set permissions: {}", e))?;
            }
        }
    }

    Ok(())
}

// Hàm hỗ trợ copy thư mục đệ quy (thay thế cho fs::rename để đa nền tảng)
fn copy_dir_recursive(source: &Path, target: &Path) -> Result<(), String> {
    if !source.exists() {
        return Err(format!("Source directory không tồn tại: {:?}", source));
    }

    if !target.exists() {
        fs::create_dir_all(target).map_err(|e| format!("Không thể tạo thư mục target: {}", e))?;
    }

    let entries =
        fs::read_dir(source).map_err(|e| format!("Không thể đọc thư mục source: {}", e))?;

    for entry in entries {
        let entry = entry.map_err(|e| format!("Lỗi đọc entry trong copy: {}", e))?;
        let source_path = entry.path();
        let file_name = source_path.file_name().unwrap();
        let target_path = target.join(file_name);

        if source_path.is_dir() {
            copy_dir_recursive(&source_path, &target_path)?;
        } else {
            fs::copy(&source_path, &target_path)
                .map_err(|e| format!("Không thể copy file: {}", e))?;
        }
    }

    Ok(())
}

// Hàm hỗ trợ merge hai thư mục
fn merge_directories(source: &Path, target: &Path) -> Result<(), String> {
    if !source.exists() {
        return Err(format!("Source directory không tồn tại: {:?}", source));
    }

    let entries =
        fs::read_dir(source).map_err(|e| format!("Không thể đọc thư mục source: {}", e))?;

    for entry in entries {
        let entry = entry.map_err(|e| format!("Lỗi đọc entry trong merge: {}", e))?;
        let source_path = entry.path();
        let file_name = source_path.file_name().unwrap();
        let target_path = target.join(file_name);

        if source_path.is_dir() {
            // Nếu là thư mục, tạo và merge đệ quy
            if !target_path.exists() {
                fs::create_dir_all(&target_path)
                    .map_err(|e| format!("Không thể tạo thư mục target: {}", e))?;
            }
            merge_directories(&source_path, &target_path)?;
        } else {
            // Nếu là file, copy over (ghi đè nếu tồn tại)
            fs::copy(&source_path, &target_path)
                .map_err(|e| format!("Không thể copy file: {}", e))?;
        }
    }

    Ok(())
}
