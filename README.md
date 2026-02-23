# GameForge Toolkit

![Version](https://img.shields.io/badge/version-0.1.0-blue)
![License](https://img.shields.io/badge/license-MIT-green)
![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20Windows-lightgrey)

## Overview

**GameForge Toolkit** is a comprehensive desktop application for managing, analyzing, and reverse-engineering Android game assets and API traffic. Built with **Next.js 15** and **Tauri v2**, it combines a modern web interface with powerful Rust backend capabilities.

Supports multiple games through a dynamic **Game Profile** system — including built-in profiles (e.g., King God Castle) and user-created custom profiles with per-game AES keys, API headers, CDN config, and engine type.

## Features

### 🎮 Game Profile System

- **Multi-Game Support**: Create and manage profiles for different games with custom configurations.
- **3-Step Profile Wizard**: Guided setup — Basic Info (name, icon) → Game Details (package ID, engine) → Review & Save.
- **Profile Import/Export**: Share game profiles as JSON files between users.
- **Custom Icons**: Upload PNG, JPG, GIF, WebP, or SVG icons for each profile.
- **Supported Engines**: Unity, Unreal, Godot, Cocos2d-JS, and custom engines.
- **Game Selection Landing Page**: Choose or create profiles on startup with animated UI.
- **Profile Settings**: Per-profile AES encryption key, API headers, and CDN regex configuration.

### 🛠️ Core Tools

- **MITM Proxy**: Intercept and decrypt HTTPS traffic between game client and server.
- **Traffic Analysis**: View captured API requests/responses with automatic AES decryption (configurable per profile).
- **Game Installer**: Download XAPK files directly with version tracking.
- **Asset Converter (C2U)**: Convert XAPK/APK files to Unity projects using AssetRipper.
- **Version Comparison**: Diff two Unity project versions to detect new content.
- **IL2CPP Dumper**: Extract C# metadata from IL2CPP binaries.
- **Config Files Viewer**: Browse and read game XML configuration files.

### 🎯 Technical Highlights

- **Dynamic Profiles**: Configure AES keys, API headers, and CDN regex per game.
- **MITM TLS Interception**: Self-signed CA certificate generation per domain.
- **Automatic Tool Management**: Bundled dependency manager for AssetRipper, apkeep, Il2CppDumper.
- **Unity Asset Parsing**: Native parsing of YAML prefabs and assets.
- **Internationalization**: English and Vietnamese (i18n with i18next).
- **Cross-Platform**: Windows and Linux support.

## Documentation

Full documentation is available in the [`docs/`](./docs/) directory.

- **[Proxy Guide](./docs/PROXY.md)**: Setup, commands, and troubleshooting for traffic interception.
- **[Tools Guide](./docs/TOOLS.md)**: Dependency management and external tool configuration.
- **[Development Guide](./docs/DEVELOPMENT.md)**: Architecture, code structure, and contribution guide.
- **[Version Comparison](./docs/VERSION_COMPARISON.md)**: How version diffing works.

## Installation

1. Clone the repository:

    ```bash
    git clone https://github.com/nowl-it/GameForge-Toolkit.git
    cd GameForge-Toolkit
    ```

2. Install dependencies:

    ```bash
    pnpm install
    ```

## Usage

### Development

```bash
# Start Next.js + Tauri dev environment
pnpm tauri dev
```

### Production Build

```bash
# Build desktop application
pnpm tauri build
```

## Contributing

Please read the [Development Guide](./docs/DEVELOPMENT.md) for architecture details and coding standards.

1. Fork the repository.
2. Create a feature branch.
3. Submit a Pull Request.

## License

This project is licensed under the MIT License. See the [LICENSE](./LICENSE) file for details.

## Acknowledgments

- **Tauri Team**: For the amazing desktop framework.
- **AssetRipper**: For the Unity extraction tools.
