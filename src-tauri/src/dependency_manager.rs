use std::{
    fs::{self, File},
    io::{copy, Write},
    path::{Path, PathBuf},
    process::Command,
};
use tauri::{AppHandle, Emitter};

/// Tool dependency configuration
#[derive(Debug, Clone)]
pub struct ToolDependency {
    pub name: String,
    pub binary_name: String,
    pub github_repo: String,
    pub release_tag: Option<String>, // None = latest
    pub build_required: bool,
    pub check_command: Vec<String>,
    pub install_path: Option<PathBuf>, // Custom install directory
}

/// Download and setup progress event
#[derive(Clone, serde::Serialize)]
pub struct SetupProgress {
    pub tool: String,
    pub stage: String, // "checking" | "downloading" | "building" | "complete" | "error"
    pub progress: u32, // 0-100
    pub message: String,
}

impl ToolDependency {
    /// Check if tool is available and working
    pub fn check(&self) -> bool {
        let binary_path = self.get_binary_path();
        if !binary_path.exists() {
            return false;
        }

        // Make executable on Unix
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if let Ok(metadata) = fs::metadata(&binary_path) {
                let mut perms = metadata.permissions();
                perms.set_mode(0o755);
                let _ = fs::set_permissions(&binary_path, perms);
            }
        }

        // Special handling for Il2CppDumper on Unix - check dotnet runtime
        #[cfg(not(target_os = "windows"))]
        if self.name == "Il2CppDumper" {
            // Check if the wrapper script exists
            if !binary_path.exists() {
                return false;
            }

            // Check if dotnet is available
            match Command::new("which").arg("dotnet").output() {
                Ok(output) if output.status.success() => return true,
                _ => {
                    eprintln!("Il2CppDumper requires dotnet runtime (dotnet-runtime-7.0 or later)");
                    return false;
                }
            }
        }

        // If no check command, just verify file exists and is executable
        if self.check_command.is_empty() {
            return true;
        }

        // Try to run check command with timeout
        match Command::new(&binary_path)
            .args(&self.check_command)
            .output()
        {
            Ok(output) => {
                // Some tools exit with non-zero even for --version/--help
                // So we check if there's any output (stdout or stderr)
                !output.stdout.is_empty() || !output.stderr.is_empty() || output.status.success()
            }
            Err(_) => false,
        }
    }

    /// Get expected binary path
    fn get_binary_path(&self) -> PathBuf {
        let exe_suffix = if cfg!(target_os = "windows") {
            ".exe"
        } else {
            ""
        };

        // Use custom install path if provided, otherwise use default in app data directory
        let base_dir = if let Some(ref install_path) = self.install_path {
            PathBuf::from(install_path)
        } else {
            // Use user's local data directory: ~/.local/share/rg-toolkit/tools
            dirs::data_local_dir()
                .expect("Failed to get user data directory")
                .join("rg-toolkit")
                .join("tools")
        };

        // Each tool gets its own subdirectory: tools/{tool_name}/{binary_name}
        base_dir
            .join(&self.name)
            .join(format!("{}{}", self.binary_name, exe_suffix))
    }

    /// Download and setup the tool
    pub async fn setup(&self, app_handle: &AppHandle) -> Result<(), String> {
        self.emit_progress(app_handle, "checking", 0, "Checking tool availability");

        if self.check() {
            self.emit_progress(app_handle, "complete", 100, "Tool already available");
            return Ok(());
        }

        self.emit_progress(
            app_handle,
            "downloading",
            10,
            "Determining download strategy",
        );

        if self.build_required {
            self.setup_from_source(app_handle).await
        } else {
            self.setup_prebuilt(app_handle).await
        }
    }

    /// Download prebuilt binary from GitHub releases
    async fn setup_prebuilt(&self, app_handle: &AppHandle) -> Result<(), String> {
        self.emit_progress(
            app_handle,
            "downloading",
            20,
            "Fetching release information",
        );

        let release_url = if let Some(tag) = &self.release_tag {
            format!(
                "https://api.github.com/repos/{}/releases/tags/{}",
                self.github_repo, tag
            )
        } else {
            format!(
                "https://api.github.com/repos/{}/releases/latest",
                self.github_repo
            )
        };

        // Get release info
        let client = reqwest::Client::builder()
            .user_agent("GameForge-Toolkit")
            .build()
            .map_err(|e| format!("Failed to create HTTP client: {}", e))?;

        let release: serde_json::Value = client
            .get(&release_url)
            .send()
            .await
            .map_err(|e| format!("Failed to fetch release: {}", e))?
            .json()
            .await
            .map_err(|e| format!("Failed to parse release JSON: {}", e))?;

        // Find appropriate asset for current platform
        let platform = if cfg!(target_os = "windows") {
            "windows"
        } else if cfg!(target_os = "linux") {
            "linux"
        } else if cfg!(target_os = "macos") {
            "macos"
        } else {
            return Err("Unsupported platform".to_string());
        };

        let arch = if cfg!(target_arch = "x86_64") {
            "x64"
        } else if cfg!(target_arch = "aarch64") {
            "arm64"
        } else {
            return Err("Unsupported architecture".to_string());
        };

        let assets = release["assets"]
            .as_array()
            .ok_or("No assets found in release")?;

        // Multiple patterns for matching (different tools use different conventions)
        let platform_patterns = if cfg!(target_os = "windows") {
            vec!["windows", "win", "pc-windows", "msvc"]
        } else if cfg!(target_os = "linux") {
            vec!["linux", "unknown-linux", "linux-gnu"]
        } else if cfg!(target_os = "macos") {
            vec!["macos", "darwin", "apple"]
        } else {
            vec![]
        };

        let arch_patterns = if cfg!(target_arch = "x86_64") {
            vec!["x64", "x86_64", "amd64"]
        } else if cfg!(target_arch = "aarch64") {
            vec!["arm64", "aarch64"]
        } else {
            vec![]
        };

        let asset = assets
            .iter()
            .find(|a| {
                let name = a["name"].as_str().unwrap_or("").to_lowercase();

                // Skip signature files and other metadata
                if name.ends_with(".sig") || name.ends_with(".sha256") || name.ends_with(".asc") {
                    return false;
                }

                // Skip Android binaries when we need Linux
                if cfg!(target_os = "linux") && name.contains("android") {
                    return false;
                }

                // Special handling for Il2CppDumper (.NET packages)
                if self.name == "Il2CppDumper" {
                    // On Unix: accept net6/net7 packages, exclude Windows-specific ones
                    #[cfg(not(target_os = "windows"))]
                    {
                        if name.contains("win") {
                            return false;
                        }
                        // Prefer net7, fallback to net6
                        return name.contains("net7") || name.contains("net6");
                    }

                    // On Windows: accept Windows-specific packages
                    #[cfg(target_os = "windows")]
                    {
                        return name.contains("win");
                    }
                }

                // Check if name matches any platform pattern
                let has_platform = platform_patterns.iter().any(|p| name.contains(p));

                // Check if name matches any arch pattern
                let has_arch = arch_patterns.iter().any(|a| name.contains(a));

                // Check if it's a valid format (archive or direct binary)
                let is_archive = name.ends_with(".zip")
                    || name.ends_with(".tar.gz")
                    || name.ends_with(".tgz")
                    || name.ends_with(".exe");

                // For non-Windows, also accept direct binaries (no extension)
                let is_direct_binary = if cfg!(target_os = "windows") {
                    false // Windows always needs .exe
                } else {
                    // Check if it's a binary by not having common non-binary extensions
                    !name.ends_with(".md")
                        && !name.ends_with(".txt")
                        && !name.ends_with(".json")
                        && !name.ends_with(".xml")
                };

                has_platform && has_arch && (is_archive || is_direct_binary)
            })
            .ok_or(format!(
                "No compatible binary found for {}-{}. Available assets: {}",
                platform,
                arch,
                assets
                    .iter()
                    .filter_map(|a| a["name"].as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ))?;

        let download_url = asset["browser_download_url"]
            .as_str()
            .ok_or("No download URL found")?;
        let asset_name = asset["name"].as_str().unwrap_or("download");

        self.emit_progress(
            app_handle,
            "downloading",
            30,
            &format!("Downloading from: {}", download_url),
        );

        // Download file
        let response = client
            .get(download_url)
            .send()
            .await
            .map_err(|e| format!("Failed to download: {}", e))?;

        let total_size = response.content_length().unwrap_or(0);
        let temp_dir = std::env::temp_dir();
        let temp_file = temp_dir.join(asset_name);

        self.emit_progress(
            app_handle,
            "downloading",
            35,
            &format!("Saving to: {}", temp_file.display()),
        );

        let mut file =
            File::create(&temp_file).map_err(|e| format!("Failed to create temp file: {}", e))?;
        let mut downloaded = 0u64;

        // Stream download with progress updates
        use futures_util::StreamExt;
        let mut stream = response.bytes_stream();

        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|e| format!("Failed to read download chunk: {}", e))?;

            file.write_all(&chunk)
                .map_err(|e| format!("Failed to write chunk: {}", e))?;

            downloaded += chunk.len() as u64;

            // Update progress (35-65% range for download)
            if total_size > 0 {
                let progress = 35 + ((downloaded * 30) / total_size) as u32;
                let mb_downloaded = downloaded as f64 / 1_048_576.0;
                let mb_total = total_size as f64 / 1_048_576.0;
                self.emit_progress(
                    app_handle,
                    "downloading",
                    progress,
                    &format!("Downloading... {:.1}/{:.1} MB", mb_downloaded, mb_total),
                );
            } else {
                // Unknown size, just show downloaded amount
                let mb_downloaded = downloaded as f64 / 1_048_576.0;
                self.emit_progress(
                    app_handle,
                    "downloading",
                    50,
                    &format!("Downloading... {:.1} MB", mb_downloaded),
                );
            }
        }

        self.emit_progress(
            app_handle,
            "downloading",
            65,
            &format!(
                "Download complete ({:.1} MB)",
                downloaded as f64 / 1_048_576.0
            ),
        );

        // Extract and install
        let install_path = self.get_binary_path();
        self.emit_progress(
            app_handle,
            "building",
            70,
            &format!("Extracting to: {}", install_path.display()),
        );
        self.extract_and_install(&temp_file)?;

        // Verify installation with retry (OS needs time to update file system)
        self.emit_progress(app_handle, "building", 90, "Verifying installation");

        let mut retries = 3;
        let mut last_error = String::new();
        while retries > 0 {
            if self.check() {
                self.emit_progress(app_handle, "complete", 100, "Setup complete");
                return Ok(());
            }

            // Collect detailed error info
            let binary_path = self.get_binary_path();
            if !binary_path.exists() {
                last_error = format!("Binary not found at: {}", binary_path.display());
            } else {
                // Try to run the check command and capture output
                let check_result = Command::new(&binary_path)
                    .args(&self.check_command)
                    .output();

                match check_result {
                    Ok(output) => {
                        if !output.status.success() {
                            last_error = format!(
                                "Check command failed. stdout: {}, stderr: {}",
                                String::from_utf8_lossy(&output.stdout),
                                String::from_utf8_lossy(&output.stderr)
                            );
                        } else {
                            // Command succeeded but check() returned false somehow
                            last_error = "Check succeeded but verification failed".to_string();
                        }
                    }
                    Err(e) => {
                        last_error = format!(
                            "Failed to execute check command: {} at {}",
                            e,
                            binary_path.display()
                        );
                    }
                }
            }

            retries -= 1;
            if retries > 0 {
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        }

        Err(format!("Installation verification failed: {}", last_error))
    }

    /// Build from source (for tools that need compilation)
    async fn setup_from_source(&self, app_handle: &AppHandle) -> Result<(), String> {
        let repo_url = format!("https://github.com/{}", self.github_repo);
        self.emit_progress(
            app_handle,
            "downloading",
            20,
            &format!("Cloning from: {}", repo_url),
        );

        let temp_dir = std::env::temp_dir().join(format!("rg-build-{}", self.name));
        if temp_dir.exists() {
            fs::remove_dir_all(&temp_dir)
                .map_err(|e| format!("Failed to clean temp dir: {}", e))?;
        }

        self.emit_progress(
            app_handle,
            "downloading",
            25,
            &format!("Build directory: {}", temp_dir.display()),
        );

        // Clone repository
        let clone_output = Command::new("git")
            .args([
                "clone",
                "--depth",
                "1",
                &format!("https://github.com/{}", self.github_repo),
                temp_dir.to_str().unwrap(),
            ])
            .output()
            .map_err(|e| format!("Failed to clone repository (git not found?): {}", e))?;

        if !clone_output.status.success() {
            return Err(format!(
                "Git clone failed: {}",
                String::from_utf8_lossy(&clone_output.stderr)
            ));
        }

        self.emit_progress(app_handle, "building", 40, "Building from source");

        // Detect build system and build
        let built_binary = self.build_project(&temp_dir, app_handle)?;

        // Get target path and ensure parent directory exists
        let target_path = self.get_binary_path();
        if let Some(parent) = target_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create parent directory: {}", e))?;
        }

        // Copy built binary
        self.emit_progress(
            app_handle,
            "building",
            80,
            &format!("Installing to: {}", target_path.display()),
        );
        fs::copy(&built_binary, &target_path)
            .map_err(|e| format!("Failed to copy binary: {}", e))?;

        // Make executable
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&target_path)
                .map_err(|e| format!("Failed to get metadata: {}", e))?
                .permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&target_path, perms)
                .map_err(|e| format!("Failed to set permissions: {}", e))?;
        }

        // Cleanup
        let _ = fs::remove_dir_all(&temp_dir);

        // Verify
        if !self.check() {
            return Err("Build verification failed".to_string());
        }

        self.emit_progress(app_handle, "complete", 100, "Build complete");
        Ok(())
    }

    /// Build project based on detected build system
    fn build_project(&self, project_dir: &Path, app_handle: &AppHandle) -> Result<PathBuf, String> {
        // Try Cargo (Rust)
        if project_dir.join("Cargo.toml").exists() {
            self.emit_progress(app_handle, "building", 50, "Building with Cargo");
            return self.build_cargo(project_dir);
        }

        // Try Go
        if project_dir.join("go.mod").exists() {
            self.emit_progress(app_handle, "building", 50, "Building with Go");
            return self.build_go(project_dir);
        }

        // Try Node.js/npm
        if project_dir.join("package.json").exists() {
            self.emit_progress(app_handle, "building", 50, "Building with npm");
            return self.build_npm(project_dir);
        }

        // Try Makefile
        if project_dir.join("Makefile").exists() {
            self.emit_progress(app_handle, "building", 50, "Building with Make");
            return self.build_make(project_dir);
        }

        Err("No supported build system detected".to_string())
    }

    /// Build Rust project with Cargo
    fn build_cargo(&self, project_dir: &Path) -> Result<PathBuf, String> {
        let output = Command::new("cargo")
            .current_dir(project_dir)
            .args(["build", "--release"])
            .output()
            .map_err(|e| format!("Failed to run cargo (Rust not installed?): {}", e))?;

        if !output.status.success() {
            return Err(format!(
                "Cargo build failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        let exe_name = if cfg!(target_os = "windows") {
            format!("{}.exe", self.binary_name)
        } else {
            self.binary_name.clone()
        };

        let binary_path = project_dir.join("target").join("release").join(&exe_name);

        if binary_path.exists() {
            Ok(binary_path)
        } else {
            Err(format!("Built binary not found at {:?}", binary_path))
        }
    }

    /// Build Go project
    fn build_go(&self, project_dir: &Path) -> Result<PathBuf, String> {
        let exe_name = if cfg!(target_os = "windows") {
            format!("{}.exe", self.binary_name)
        } else {
            self.binary_name.clone()
        };

        let output_path = project_dir.join(&exe_name);

        let output = Command::new("go")
            .current_dir(project_dir)
            .args(["build", "-o", output_path.to_str().unwrap()])
            .output()
            .map_err(|e| format!("Failed to run go (Go not installed?): {}", e))?;

        if !output.status.success() {
            return Err(format!(
                "Go build failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        Ok(output_path)
    }

    /// Build Node.js project
    fn build_npm(&self, project_dir: &Path) -> Result<PathBuf, String> {
        // Install dependencies
        let install_output = Command::new("npm")
            .current_dir(project_dir)
            .args(["install"])
            .output()
            .map_err(|e| format!("Failed to run npm (Node.js not installed?): {}", e))?;

        if !install_output.status.success() {
            return Err(format!(
                "npm install failed: {}",
                String::from_utf8_lossy(&install_output.stderr)
            ));
        }

        // Build
        let build_output = Command::new("npm")
            .current_dir(project_dir)
            .args(["run", "build"])
            .output()
            .map_err(|e| format!("Failed to run npm build: {}", e))?;

        if !build_output.status.success() {
            return Err(format!(
                "npm build failed: {}",
                String::from_utf8_lossy(&build_output.stderr)
            ));
        }

        // Try to find built binary in common locations
        let possible_paths = vec![
            project_dir.join("dist").join(&self.binary_name),
            project_dir.join("build").join(&self.binary_name),
            project_dir.join("bin").join(&self.binary_name),
        ];

        for path in possible_paths {
            if path.exists() {
                return Ok(path);
            }
        }

        Err("Built binary not found in expected locations".to_string())
    }

    /// Build with Makefile
    fn build_make(&self, project_dir: &Path) -> Result<PathBuf, String> {
        let output = Command::new("make")
            .current_dir(project_dir)
            .output()
            .map_err(|e| format!("Failed to run make (Make not installed?): {}", e))?;

        if !output.status.success() {
            return Err(format!(
                "Make failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        // Try to find built binary
        let exe_name = if cfg!(target_os = "windows") {
            format!("{}.exe", self.binary_name)
        } else {
            self.binary_name.clone()
        };

        let possible_paths = vec![
            project_dir.join(&exe_name),
            project_dir.join("bin").join(&exe_name),
            project_dir.join("build").join(&exe_name),
        ];

        for path in possible_paths {
            if path.exists() {
                return Ok(path);
            }
        }

        Err("Built binary not found".to_string())
    }

    /// Extract downloaded archive and install binary
    fn extract_and_install(&self, archive_path: &Path) -> Result<(), String> {
        // Get the tools directory from binary path (parent directory)
        let binary_path = self.get_binary_path();
        let tools_dir = binary_path
            .parent()
            .ok_or("Failed to get parent directory of binary path")?
            .to_path_buf();

        fs::create_dir_all(&tools_dir).map_err(|e| format!("Failed to create tools dir: {}", e))?;

        let file_name = archive_path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_lowercase();

        if file_name.ends_with(".zip") {
            self.extract_zip(archive_path, &tools_dir)?;

            // Special handling for Il2CppDumper on Unix (it's a .NET app, not native binary)
            #[cfg(not(target_os = "windows"))]
            if self.name == "Il2CppDumper" {
                self.create_il2cpp_wrapper(&tools_dir)?;
            } else {
                // After extraction, find and move the binary to expected location
                self.find_and_move_binary(&tools_dir)?;
            }

            #[cfg(target_os = "windows")]
            {
                // After extraction, find and move the binary to expected location
                self.find_and_move_binary(&tools_dir)?;
            }
        } else if file_name.ends_with(".tar.gz") || file_name.ends_with(".tgz") {
            self.extract_tar_gz(archive_path, &tools_dir)?;
            // After extraction, find and move the binary to expected location
            self.find_and_move_binary(&tools_dir)?;
        } else if file_name.ends_with(".exe") {
            // Direct Windows binary
            let target = self.get_binary_path();
            // Ensure parent directory exists
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create parent directory: {}", e))?;
            }
            fs::copy(archive_path, &target).map_err(|e| format!("Failed to copy binary: {}", e))?;
        } else {
            // Might be a direct binary without extension (Linux/Mac)
            // Copy it to target path and make executable
            let target = self.get_binary_path();
            // Ensure parent directory exists
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create parent directory: {}", e))?;
            }
            fs::copy(archive_path, &target).map_err(|e| format!("Failed to copy binary: {}", e))?;

            // Make executable on Unix
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = fs::metadata(&target)
                    .map_err(|e| format!("Failed to get metadata: {}", e))?
                    .permissions();
                perms.set_mode(0o755);
                fs::set_permissions(&target, perms)
                    .map_err(|e| format!("Failed to set permissions: {}", e))?;
            }
        }

        Ok(())
    }

    /// Find the binary in extracted directory and move to expected location
    fn find_and_move_binary(&self, search_dir: &Path) -> Result<(), String> {
        let expected_path = self.get_binary_path();

        // If binary already exists at expected location, we're done
        if expected_path.exists() {
            return Ok(());
        }

        // Search for the binary recursively
        let binary_name_with_ext = if cfg!(target_os = "windows") {
            format!("{}.exe", self.binary_name)
        } else {
            self.binary_name.clone()
        };

        let found_binary = Self::find_file_recursive(search_dir, &binary_name_with_ext)?;

        // Ensure parent directory exists for expected path
        if let Some(parent) = expected_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create parent directory: {}", e))?;
        }

        // Move/copy the found binary to expected location
        fs::rename(&found_binary, &expected_path)
            .or_else(|_| fs::copy(&found_binary, &expected_path).map(|_| ()))
            .map_err(|e| format!("Failed to move binary to target location: {}", e))?;

        // Make executable on Unix
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&expected_path)
                .map_err(|e| format!("Failed to get metadata: {}", e))?
                .permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&expected_path, perms)
                .map_err(|e| format!("Failed to set permissions: {}", e))?;
        }

        Ok(())
    }

    /// Create wrapper script for Il2CppDumper on Unix (it's a .NET application)
    #[cfg(not(target_os = "windows"))]
    fn create_il2cpp_wrapper(&self, extracted_dir: &Path) -> Result<(), String> {
        let wrapper_path = self.get_binary_path();

        // Ensure parent directory exists
        if let Some(parent) = wrapper_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create parent directory: {}", e))?;
        }

        // Find the main DLL
        let dll_path = Self::find_file_recursive(extracted_dir, "Il2CppDumper.dll")?;

        // Create bash wrapper script
        let wrapper_content = format!(
            "#!/bin/bash\n\
            # Il2CppDumper wrapper script\n\
            SCRIPT_DIR=\"$(cd \"$(dirname \"${{BASH_SOURCE[0]}}\")\" && pwd)\"\n\
            exec dotnet \"{}\" \"$@\"\n",
            dll_path.display()
        );

        fs::write(&wrapper_path, wrapper_content)
            .map_err(|e| format!("Failed to write wrapper script: {}", e))?;

        // Make executable
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&wrapper_path)
            .map_err(|e| format!("Failed to get metadata: {}", e))?
            .permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&wrapper_path, perms)
            .map_err(|e| format!("Failed to set permissions: {}", e))?;

        Ok(())
    }

    /// Recursively search for a file by name
    fn find_file_recursive(dir: &Path, filename: &str) -> Result<PathBuf, String> {
        use glob::glob;

        let pattern = format!("{}/**/{}", dir.display(), filename);
        let mut matches: Vec<PathBuf> = glob(&pattern)
            .map_err(|e| format!("Failed to create glob pattern: {}", e))?
            .filter_map(Result::ok)
            .collect();

        // Also check the root directory
        let root_path = dir.join(filename);
        if root_path.exists() {
            matches.push(root_path);
        }

        if matches.is_empty() {
            return Err(format!(
                "Binary '{}' not found in extracted files",
                filename
            ));
        }

        // Return the first match
        Ok(matches[0].clone())
    }

    /// Extract ZIP archive
    fn extract_zip(&self, archive_path: &Path, target_dir: &Path) -> Result<(), String> {
        let file = File::open(archive_path).map_err(|e| format!("Failed to open ZIP: {}", e))?;
        let mut archive =
            zip::ZipArchive::new(file).map_err(|e| format!("Failed to read ZIP: {}", e))?;

        for i in 0..archive.len() {
            let mut file = archive
                .by_index(i)
                .map_err(|e| format!("Failed to read ZIP entry: {}", e))?;
            let outpath = target_dir.join(file.name());

            if file.name().ends_with('/') {
                fs::create_dir_all(&outpath)
                    .map_err(|e| format!("Failed to create directory: {}", e))?;
            } else {
                if let Some(p) = outpath.parent() {
                    fs::create_dir_all(p)
                        .map_err(|e| format!("Failed to create parent dir: {}", e))?;
                }
                let mut outfile =
                    File::create(&outpath).map_err(|e| format!("Failed to create file: {}", e))?;
                copy(&mut file, &mut outfile)
                    .map_err(|e| format!("Failed to extract file: {}", e))?;

                // Set permissions on Unix
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    if let Some(mode) = file.unix_mode() {
                        let mut perms = fs::metadata(&outpath)
                            .map_err(|e| format!("Failed to get metadata: {}", e))?
                            .permissions();
                        perms.set_mode(mode);
                        fs::set_permissions(&outpath, perms)
                            .map_err(|e| format!("Failed to set permissions: {}", e))?;
                    }
                }
            }
        }

        Ok(())
    }

    /// Extract tar.gz archive
    fn extract_tar_gz(&self, archive_path: &Path, target_dir: &Path) -> Result<(), String> {
        use flate2::read::GzDecoder;
        use tar::Archive;

        let file = File::open(archive_path).map_err(|e| format!("Failed to open tar.gz: {}", e))?;
        let decoder = GzDecoder::new(file);
        let mut archive = Archive::new(decoder);

        archive
            .unpack(target_dir)
            .map_err(|e| format!("Failed to extract tar.gz: {}", e))?;

        Ok(())
    }

    /// Emit progress event to frontend
    fn emit_progress(&self, app_handle: &AppHandle, stage: &str, progress: u32, message: &str) {
        let _ = app_handle.emit(
            "tool-setup-progress",
            SetupProgress {
                tool: self.name.clone(),
                stage: stage.to_string(),
                progress,
                message: message.to_string(),
            },
        );
    }
}

/// Get list of required tools
pub fn get_required_tools(install_path: Option<PathBuf>) -> Vec<ToolDependency> {
    vec![
        // AssetRipper - CLI version for automated processing
        ToolDependency {
            name: "AssetRipper".to_string(),
            binary_name: "AssetRipper.GUI.Free".to_string(),
            github_repo: "nowl-it/AssetRipperCLI".to_string(),
            release_tag: None,
            build_required: false,
            check_command: vec!["--version".to_string()],
            install_path: install_path.clone(),
        },
        // apkeep - Prebuilt binaries available
        ToolDependency {
            name: "apkeep".to_string(),
            binary_name: "apkeep".to_string(),
            github_repo: "EFForg/apkeep".to_string(),
            release_tag: None,
            build_required: false,
            check_command: vec!["--version".to_string()],
            install_path: install_path.clone(),
        },
        // Il2CppDumper - Unity IL2CPP metadata dumper
        ToolDependency {
            name: "Il2CppDumper".to_string(),
            binary_name: if cfg!(target_os = "windows") {
                "Il2CppDumper".to_string()
            } else {
                "il2cpp-dumper".to_string()
            },
            github_repo: "Perfare/Il2CppDumper".to_string(),
            release_tag: None,
            build_required: false,
            check_command: if cfg!(target_os = "windows") {
                vec!["--help".to_string()]
            } else {
                // On Unix, check if dotnet is available
                vec![]
            },
            install_path: install_path.clone(),
        },
    ]
}

/// Check all required tools
#[tauri::command]
pub async fn check_dependencies(
    install_path: Option<String>,
) -> Result<Vec<(String, bool)>, String> {
    let path = install_path.map(PathBuf::from);
    let tools = get_required_tools(path);
    let mut results = Vec::new();

    for tool in tools {
        results.push((tool.name.clone(), tool.check()));
    }

    Ok(results)
}

/// Setup all missing dependencies
#[tauri::command]
pub async fn setup_dependencies(
    app_handle: AppHandle,
    install_path: Option<String>,
) -> Result<(), String> {
    let path = install_path.map(PathBuf::from);

    // Create tools directory if it doesn't exist
    if let Some(ref p) = path {
        fs::create_dir_all(p).map_err(|e| format!("Failed to create tools directory: {}", e))?;
    }

    let tools = get_required_tools(path);

    for tool in tools {
        if !tool.check() {
            tool.setup(&app_handle).await?;
        }
    }

    Ok(())
}

/// Setup specific dependency
#[tauri::command]
pub async fn setup_dependency(
    app_handle: AppHandle,
    tool_name: String,
    install_path: Option<String>,
) -> Result<(), String> {
    let path = install_path.map(PathBuf::from);

    // Create tools directory if it doesn't exist
    if let Some(ref p) = path {
        fs::create_dir_all(p).map_err(|e| format!("Failed to create tools directory: {}", e))?;
    }

    let tools = get_required_tools(path);

    let tool = tools
        .into_iter()
        .find(|t| t.name == tool_name)
        .ok_or(format!("Unknown tool: {}", tool_name))?;

    tool.setup(&app_handle).await
}
