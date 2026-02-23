use std::path::{Path, PathBuf};
use tokio::process::Command;

/// Get XML extractor executable path (bundled binary or Python fallback)
pub async fn get_extractor_executable() -> Result<PathBuf, String> {
    // Try bundled extractor binary first
    if let Ok(bundled) = get_bundled_extractor() {
        if bundled.exists() {
            println!("[Extractor] Using bundled binary: {:?}", bundled);
            return Ok(bundled);
        }
    }

    // Fallback to Python + script approach
    println!("[Extractor] Bundled binary not found, falling back to Python...");
    Err("Bundled extractor not available, use get_python_executable() instead".to_string())
}

/// Get path to bundled XML extractor binary
fn get_bundled_extractor() -> Result<PathBuf, String> {
    let target = if cfg!(target_os = "linux") {
        "extract_xml-x86_64-unknown-linux-gnu"
    } else if cfg!(target_os = "macos") {
        if cfg!(target_arch = "aarch64") {
            "extract_xml-aarch64-apple-darwin"
        } else {
            "extract_xml-x86_64-apple-darwin"
        }
    } else if cfg!(target_os = "windows") {
        "extract_xml-x86_64-pc-windows-msvc.exe"
    } else {
        return Err("Unsupported platform".to_string());
    };

    // Check in binaries directory (development)
    let dev_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("binaries")
        .join(target);

    if dev_path.exists() {
        return Ok(dev_path);
    }

    // Check in bundled resources (production)
    if let Ok(exe_dir) = std::env::current_exe() {
        if let Some(parent) = exe_dir.parent() {
            let prod_path = parent.join("binaries").join(target);
            if prod_path.exists() {
                return Ok(prod_path);
            }
        }
    }

    Err(format!("Bundled extractor not found: {}", target))
}

/// Get Python executable path (system only) - LEGACY FALLBACK
/// Only used if bundled extractor binary is not available
pub async fn get_python_executable() -> Result<PathBuf, String> {
    // Try system Python only (no portable Python download)
    if let Ok(system_python) = find_system_python().await {
        println!("[Python] Using system Python: {:?}", system_python);
        return Ok(system_python);
    }

    Err(
        "System Python not found. Please install Python 3.7+ or use the bundled extractor binary."
            .to_string(),
    )
}

/// Find system Python installation
async fn find_system_python() -> Result<PathBuf, String> {
    // Try common Python commands
    let commands = if cfg!(target_os = "windows") {
        vec!["python", "python3", "py"]
    } else {
        vec!["python3", "python"]
    };

    for cmd in commands {
        let result = Command::new(cmd).arg("--version").output().await;

        if let Ok(output) = result {
            if output.status.success() {
                let version = String::from_utf8_lossy(&output.stdout);
                println!("[Python] Found {} - {}", cmd, version.trim());

                // Verify it's Python 3.7+
                if version.contains("Python 3.") {
                    return Ok(PathBuf::from(cmd));
                }
            }
        }
    }

    Err("System Python not found".to_string())
}

/// Install UnityPy to Python environment
pub async fn install_unitypy(python_path: &Path) -> Result<(), String> {
    println!("[Python] Installing UnityPy...");

    let pip_result = Command::new(python_path)
        .arg("-m")
        .arg("pip")
        .arg("install")
        .arg("--user")
        .arg("--quiet")
        .arg("UnityPy")
        .output()
        .await
        .map_err(|e| format!("Failed to run pip: {}", e))?;

    if pip_result.status.success() {
        println!("[Python] ✓ UnityPy installed successfully");

        // Verify installation
        let verify = Command::new(python_path)
            .arg("-c")
            .arg("import UnityPy; print(f'UnityPy {UnityPy.__version__}')")
            .output()
            .await
            .map_err(|e| format!("Failed to verify: {}", e))?;

        if verify.status.success() {
            let version_info = String::from_utf8_lossy(&verify.stdout);
            println!("[Python] {}", version_info.trim());
            Ok(())
        } else {
            Err("UnityPy installation verification failed".to_string())
        }
    } else {
        let stderr = String::from_utf8_lossy(&pip_result.stderr);
        Err(format!("Failed to install UnityPy: {}", stderr))
    }
}

/// Check if UnityPy is installed in Python environment
pub async fn check_unitypy_installed(python_path: &Path) -> Result<bool, String> {
    let check = Command::new(python_path)
        .arg("-c")
        .arg("import UnityPy")
        .output()
        .await
        .map_err(|e| format!("Failed to check UnityPy: {}", e))?;

    Ok(check.status.success())
}
