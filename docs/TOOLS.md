# Tools & Dependency Manager

## 📚 Overview

The GameForge Toolkit relies on several external tools to function. The **Dependency Manager** automatically checks, downloads, and configures these tools, ensuring a seamless experience without manual setup.

### Core Tools

| Tool             | Purpose                                  | Source                                                                |
| ---------------- | ---------------------------------------- | --------------------------------------------------------------------- |
| **AssetRipper**  | Extracts assets from Unity bundles       | [AssetRipper/AssetRipper](https://github.com/AssetRipper/AssetRipper) |
| **apkeep**       | Downloads APKs/XAPKs from Google Play    | [EFForg/apkeep](https://github.com/EFForg/apkeep)                     |
| **Il2CppDumper** | Dumps C# metadata from IL2CPP binaries   | [Perfare/Il2CppDumper](https://github.com/Perfare/Il2CppDumper)       |
| **ExtractXML**   | Custom bundled binary for XML extraction | Internal (`src-tauri/src/utils/extract_xml.py`)                       |

---

## ⚡ Quick Reference

### Locations

- **Tools Directory**: `src-tauri/tools/` (Dev) or `resources/tools/` (Prod)
- **Bundled Binaries**: `binaries/`

### Auto-Setup

The app checks for tools on startup.

- **Missing?**: Shows a wizard to download/install automatically.
- **Platform**: Auto-detects Windows/Linux/macOS and Architecture (x64/arm64).

### Manual Commands

```bash
# Check versions
./tools/apkeep --version
./tools/asset-ripper/AssetRipper.GUI.Free --version

# Force Reinstall
rm -rf tools/
pnpm tauri dev # Triggers auto-setup
```

---

## 📦 Dependency Manager Architecture

### Strategy

1. **Prebuilt Binaries (Preferred)**: Downloads compiled binaries from GitHub Releases. Fast & reliable.
2. **Build from Source (Fallback)**: If no binary is available for your platform, tries to build from source (requires Rust/Go/etc.).

### Configuration (`dependency_manager.rs`)

Tools are defined with metadata:

```rust
ToolDependency {
    name: "AssetRipper",
    binary_name: "AssetRipper.GUI.Free",
    github_repo: "AssetRipper/AssetRipper",
    build_required: false,
    check_command: vec!["--version"]
}
```

---

## 🧩 Bundled Extractors (XML)

### Overview

Starting from v2.0.0, the XML extractor is a **pre-compiled executable** (~37MB) bundled with the app. This removes the need for users to have Python installed.

### Architecture

- **Source**: `extract_xml.py` (Python + UnityPy).
- **Build**: Compiled via PyInstaller into a standalone binary.
- **Fallback**: If the binary fails, the app attempts to use system Python or downloads portable Python.

### Building Extractors

To build the extractors for your current platform:

```bash
./scripts/build_extractors.sh
```

**Cross-Platform Builds**:
The GitHub Actions workflow (`build-extractors.yml`) builds for:

- Linux x64
- macOS Intel & Apple Silicon
- Windows x64

### Performance

| Method             | Startup Time | Setup Required   |
| ------------------ | ------------ | ---------------- |
| **Bundled Binary** | **~0.5s**    | **None**         |
| Portable Python    | ~2-3s        | ~60s download    |
| System Python      | ~1s          | Install Pip deps |

---

## 🧪 Troubleshooting

### "Tool not found"

- **Fix**: Delete `tools/` folder and restart the app to trigger re-download.

### Permission Denied (Linux/macOS)

- **Fix**: Run `chmod +x tools/*`. The app tries to do this automatically.

### "Too many open files" (AssetRipper)

- **Issue**: AssetRipper opens thousands of files.
- **Fix**: The app wraps the command with `ulimit -n 65535` automatically on Unix systems.

### Build Error "tools/\* not found"

- **Fix**: Ensure `src-tauri/tools/.gitkeep` exists. The build script expects the directory to exist even if empty.
