# Development & Architecture Guide

## 📚 Overview

Technical documentation for the GameForge Toolkit. This guide covers system architecture, code structure, and development workflows.

**Stack**:

- **Frontend**: Next.js 15, React 19, TailwindCSS v4, Zustand, shadcn/ui, i18next.
- **Backend**: Rust (Tauri v2), Tokio, SQLite, rustls.

---

## 🏗️ Architecture

### High-Level Layers

```mermaid
graph TD
    UI[Presentation Layer<br>Next.js + React] <-->|Tauri IPC| App[Application Layer<br>Tauri Commands]
    App <--> Domain[Domain Layer<br>Proxy, C2U, Games, Unity Parser]
    Domain <--> Infra[Infrastructure<br>FS, SQLite, Network]
```

### App Flow

```mermaid
graph LR
    Landing[Landing Page<br>Game Selection] --> Wizard[Profile Wizard<br>3-step creation]
    Landing --> Toolkit[Toolkit Layout<br>Sidebar + Pages]
    Toolkit --> Install[Install]
    Toolkit --> Convert[Convert]
    Toolkit --> Compare[Compare]
    Toolkit --> IL2CPP[IL2CPP Dumper]
    Toolkit --> Proxy[MITM Proxy]
    Toolkit --> Config[Config Files]
```

### Frontend Routes

| Route               | Component                     | Description                              |
| ------------------- | ----------------------------- | ---------------------------------------- |
| `/`                 | `page.tsx`                    | Landing page — profile selection, import |
| `/profile/new`      | `profile/new/page.tsx`        | 3-step profile wizard (create/edit)      |
| `/install`          | `(toolkit)/install/`          | APK download with version selection      |
| `/convert`          | `(toolkit)/convert/`          | XAPK → Unity conversion                  |
| `/compare`          | `(toolkit)/compare/`          | Version diff between two projects        |
| `/il2cpp-dumper`    | `(toolkit)/il2cpp-dumper/`    | IL2CPP metadata dump                     |
| `/proxy`            | `(toolkit)/proxy/`            | MITM proxy traffic viewer                |
| `/config-files`     | `(toolkit)/config-files/`     | XML config file browser                  |
| `/profile-settings` | `(toolkit)/profile-settings/` | AES key, API headers, CDN regex editor   |

### Rust Backend Modules (`src-tauri/src/`)

| Module  | File(s)                        | Purpose                                                       |
| ------- | ------------------------------ | ------------------------------------------------------------- |
| Entry   | `lib.rs`                       | ~30 Tauri commands, plugin setup, state management            |
| Games   | `games/mod.rs`, `games/kgc.rs` | Game profile system, `GameManager`, `GameProfileConfig`       |
| Proxy   | `proxy/` (5 files)             | MITM proxy v2, cert manager, TLS interception, SQLite storage |
| Crypto  | `crypto.rs`                    | AES-128-ECB decryption (base64/hex)                           |
| C2U     | `c2u.rs`                       | XAPK → Unity project via AssetRipper                          |
| Compare | `comparator.rs`                | Diff two Unity project versions                               |
| Unity   | `unity/prefab.rs`              | YAML prefab parser, GUID resolution                           |
| XML     | `xml_config.rs`                | Manifest caching, CDN download, UnityPy extraction            |
| Utils   | `utils.rs`                     | APK download, IL2CPP dumper, image processing                 |
| Deps    | `dependency_manager.rs`        | Auto-download AssetRipper, apkeep, Il2CppDumper               |
| Logger  | `logger.rs`                    | File-based structured logging                                 |
| Watcher | `file_watcher.rs`              | FS watch via `notify` crate                                   |

### State Management

| Store         | File                     | Persistence                  | Purpose                                  |
| ------------- | ------------------------ | ---------------------------- | ---------------------------------------- |
| Game          | `store/game.ts`          | Tauri Store (`setting.json`) | Active game, profile CRUD, import/export |
| App Setting   | `store/app/setting.ts`   | Tauri Store                  | Paths, locale, preferences               |
| Project       | `store/project/store.ts` | Session                      | Hero data, project path                  |
| File Explorer | `store/fileExplorer/`    | Session                      | FS tree state                            |

---

## 🎮 Game Profile System

### Data Model

```rust
pub enum GameEngine {
    Unity, Unreal, Godot, Cocos2dJS, Other(String), Unknown,
}

pub struct GameProfileConfig {
    pub id: String,
    pub name: String,
    pub package_id: Option<String>,
    pub game_engine: Option<GameEngine>,
    pub icon_path: Option<String>,
    pub aes_key: Option<String>,
    pub api_headers: HashMap<String, String>,
    pub cdn_regex: String,      // #[serde(default)]
    pub is_builtin: bool,       // #[serde(default)]
}
```

### Profile Lifecycle

1. **Create**: Landing page → "Create New Profile" → 3-step wizard
2. **Save**: `save_profile` command writes to `profiles.json` + registers in runtime `HashMap`
3. **Edit**: GameSelector → Settings icon → wizard with `?edit=id`
4. **Export**: Save as JSON file via native dialog
5. **Import**: Open JSON file → `import_profile_json` → register
6. **Delete**: `delete_profile` removes from disk + runtime

### Tauri Commands

| Command               | Description                                |
| --------------------- | ------------------------------------------ |
| `save_profile`        | Save/update profile (disk + runtime)       |
| `delete_profile`      | Remove profile (disk + runtime)            |
| `get_profile_config`  | Read single profile from disk              |
| `list_games`          | List all profiles `(id, name, is_builtin)` |
| `export_profile_json` | Export profile as JSON string              |
| `import_profile_json` | Import profile from JSON string            |
| `save_profile_icon`   | Save icon to `app_data_dir/profile_icons/` |
| `get/set_active_game` | Active profile management                  |

---

## 💻 Key Systems

### 1. Unity Asset Parsing (`unity/prefab.rs`)

Manually parses YAML files to reconstruct GameObject hierarchies without Unity Editor.

- **GUID Resolution**: Scans `.meta` files to link textures/sprites.
- **Sprite Cropping**: Uses `image` crate to crop avatars from texture atlases.

### 2. XAPK Conversion (`c2u.rs`)

1. Extract XAPK.
2. Merge split APKs (`base_assets` + `config.*`).
3. Invoke `AssetRipper` CLI.
4. Output usable Unity Project.

### 3. Version Comparison (`comparator.rs`)

- **Algorithm**: `O(n)` scan using HashSets of file paths.
- **Diff**: Detects Added, Removed, and Modified (hash/size) files.
- **Hero Detection**: Regex matching on directory names (`Fx_(\d+)`).

---

## 🐍 Python Integration

### Portable Python

- **Auto-Download**: If system Python is missing, downloads standalone build (~50MB).
- **Isolation**: Extracted to `~/.local/share/rg-toolkit/python/`.
- **UnityPy**: Automatically installed via pip.
- **Script**: `src-tauri/src/utils/extract_xml.py`.

---

## 🚀 Development Workflow

### Prerequisites

- Node.js 18+ & pnpm
- Rust 1.70+

### Commands

```bash
pnpm tauri dev    # Start Next.js + Tauri Dev
pnpm build        # Build Frontend
pnpm tauri build  # Build Release Binary
pnpm lint         # Run Biome
pnpm test         # Run Vitest
```

### Adding a New Command

1. Define function in Rust:

    ```rust
    #[tauri::command]
    fn my_cmd(arg: String) -> Result<String, String> { ... }
    ```

2. Register in `lib.rs`:

    ```rust
    .invoke_handler(tauri::generate_handler![my_cmd])
    ```

3. Call from React:

    ```ts
    import { invoke } from "@tauri-apps/api/core";
    const result = await invoke("my_cmd", { arg: "test" });
    ```
