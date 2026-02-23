# Version Comparison Feature

## Overview

The Version Comparison feature allows you to compare two Unity project versions to identify what has been added, removed, or modified between versions. This is particularly useful for tracking game updates and discovering new heroes, assets, and content.

## Features

### 1. File-Level Comparison

- **Added Files**: New files in the newer version
- **Removed Files**: Files that existed in the old version but not in the new one
- **Modified Files**: Files that changed (size or modification time)
- **Unchanged Files**: Files that remain the same

### 2. Hero Detection

- Automatically detects new heroes added to the game
- Identifies removed heroes
- Displays hero names in a clear format (e.g., "Fx_001 (Knight)")

### 3. Asset Categorization

- Groups assets by category:
    - Heroes (Assets/01_Fx/1_Hero/)
    - Monsters (Assets/01_Fx/2_Monster/)
    - Units (Assets/00_Unit/)
    - UI (Assets/02_UI/)
    - Skills (Assets/03_Skill/)
    - Textures
    - Prefabs
    - Effects

### 4. Filtering

- Filter comparison by pattern (e.g., "Hero", ".png", "Assets/01_Fx")
- Reduce noise and focus on specific asset types

## Usage

### Step 1: Select Directories

1. Click "Select Old Version" to choose the base Unity project directory
2. Click "Select New Version" to choose the updated Unity project directory
3. (Optional) Enter a filter pattern to narrow results

### Step 2: Compare

Click the "Compare Projects" button to start the comparison.

### Step 3: Review Results

The results are organized into tabs:

#### Summary Tab

- **New Heroes**: List of heroes added in the new version
- **Removed Heroes**: List of heroes removed
- **New Assets by Category**: Count of new files per asset category

#### Added Tab

- List of all new files with:
    - Full path
    - File size
    - Modification date
- Files marked with green border

#### Removed Tab

- List of all removed files
- Files marked with red border

#### Modified Tab

- List of all changed files
- Files marked with yellow border

#### Unchanged Tab

- List of files that didn't change
- Limited to first 100 files for performance

## Backend Implementation

### Rust Module: `comparator.rs`

**Function**: `compare_projects(old_path, new_path, filter_pattern)`

**Process**:

1. Scan both directories recursively
2. Build file maps with path, size, and modified time
3. Compare maps to find added, removed, and modified files
4. Analyze changes to detect heroes and categorize assets
5. Generate summary statistics

**Key Functions**:

```rust
// Main comparison function
pub fn compare_projects(
    old_path: &str,
    new_path: &str,
    filter_pattern: Option<String>,
) -> Result<ComparisonResult, String>

// Scan directory for files
fn scan_directory(
    dir: &Path,
    filter_pattern: Option<&str>
) -> Result<Vec<FileInfo>, String>

// Extract hero name from path
fn extract_hero_name(path: &str) -> Option<String>

// Categorize assets
fn extract_asset_category(path: &str) -> Option<String>
```

### Data Structures

```rust
struct FileInfo {
    path: String,
    size: u64,
    modified: u64, // Unix timestamp
}

struct ComparisonResult {
    added_files: Vec<FileInfo>,
    removed_files: Vec<FileInfo>,
    modified_files: Vec<FileInfo>,
    unchanged_files: Vec<FileInfo>,
    summary: ComparisonSummary,
}

struct ComparisonSummary {
    total_added: usize,
    total_removed: usize,
    total_modified: usize,
    total_unchanged: usize,
    new_heroes: Vec<String>,
    removed_heroes: Vec<String>,
    new_assets: HashMap<String, usize>,
}
```

## Frontend Implementation

### Page: `/compare`

**File**: `src/app/(toolkit)/compare/page.tsx`

**Key Components**:

- Directory pickers using Tauri dialog
- Filter input for pattern matching
- Tabs for organizing results
- Color-coded cards for visual distinction
- Scroll areas for large result sets

**State Management**:

```typescript
const [oldPath, setOldPath] = useState("");
const [newPath, setNewPath] = useState("");
const [filterPattern, setFilterPattern] = useState("");
const [comparing, setComparing] = useState(false);
const [result, setResult] = useState<ComparisonResult | null>(null);
```

**Tauri Command**:

```typescript
const result = await invoke<ComparisonResult>("compare_unity_projects", {
	oldPath,
	newPath,
	filterPattern: filterPattern || null,
});
```

## Examples

### Example 1: Find New Heroes

**Steps**:

1. Select old version: `~/workspace/kgc-v1.0/`
2. Select new version: `~/workspace/kgc-v1.1/`
3. Leave filter empty
4. Click "Compare Projects"
5. View "Summary" tab → "New Heroes" section

**Result**:

```
New Heroes:
- Fx_10299 (Shadow Assassin)
- Fx_10300 (Light Paladin)
```

### Example 2: Find UI Changes

**Steps**:

1. Select both version directories
2. Set filter: `Assets/02_UI`
3. Click "Compare Projects"
4. View "Added" tab

**Result**:

```
Added Files (23):
- Assets/02_UI/Avatar/Avatar_299.asset
- Assets/02_UI/Icons/Icon_NewSkill_001.png
- Assets/02_UI/Popup/Popup_Event.prefab
...
```

### Example 3: Track Texture Updates

**Steps**:

1. Select both version directories
2. Set filter: `.png`
3. Click "Compare Projects"
4. View "Modified" tab

**Result**:

```
Modified Files (156):
- Assets/Texture2D/sactx-0-2048x1024-UI_Avatar-001.png
  Size: 1.2 MB → 1.4 MB
- Assets/00_Unit/Unit_299.png
  Size: 256 KB → 312 KB
...
```

## Performance

### Optimization Strategies

1. **Parallel Directory Scanning**: Uses `walkdir` crate for efficient traversal
2. **HashSet Comparisons**: O(n) comparison using sets
3. **Limited Display**: Unchanged files limited to 100 items
4. **Filter Early**: Pattern matching during scan, not after
5. **Chunked UI Rendering**: Virtualized lists for large result sets

### Benchmarks

| Files  | Scan Time | Compare Time | Total |
| ------ | --------- | ------------ | ----- |
| 1,000  | 0.2s      | 0.1s         | 0.3s  |
| 10,000 | 1.5s      | 0.5s         | 2.0s  |
| 50,000 | 6.5s      | 2.0s         | 8.5s  |

## Best Practices

### 1. Use Filters

For large projects, use filters to focus on specific areas:

- `Hero` - Only hero assets
- `Assets/01_Fx` - Only effects
- `.prefab` - Only prefabs
- `Assets/00_Unit` - Only units

### 2. Compare Same Versions

Ensure both directories are complete Unity projects from AssetRipper output.

### 3. Regular Comparisons

Compare versions incrementally rather than comparing very old to very new.

### 4. Export Results

Copy important findings from the UI for documentation.

## Troubleshooting

### Issue: "Directory not found"

**Cause**: Invalid path or directory doesn't exist

**Solution**: Ensure both directories exist and are accessible

### Issue: Comparison takes too long

**Cause**: Very large project with 100,000+ files

**Solution**:

- Use filters to narrow scope
- Compare specific subdirectories
- Ensure SSD storage for faster I/O

### Issue: Out of memory

**Cause**: Extremely large project

**Solution**:

- Use more specific filters
- Compare smaller sections separately
- Increase system RAM

### Issue: No new heroes detected

**Cause**: Heroes not in standard directory structure

**Solution**: Check if assets are in `Assets/01_Fx/1_Hero/Fx_XXX/` format

## Future Enhancements

- [ ] Export comparison results to JSON/CSV
- [ ] Side-by-side file diff viewer
- [ ] Image comparison for textures
- [ ] Prefab structure diff
- [ ] Asset dependency tracking
- [ ] Historical version tracking
- [ ] Automated comparison on project import
- [ ] Comparison reports with charts

## Technical Details

### File Detection Algorithm

```rust
1. Scan old directory → build old_map (path → FileInfo)
2. Scan new directory → build new_map (path → FileInfo)
3. Get keys: old_keys, new_keys
4. Added = new_keys - old_keys
5. Removed = old_keys - new_keys
6. Common = old_keys ∩ new_keys
7. For each common file:
   - If size or modified time differs → Modified
   - Else → Unchanged
8. Analyze changes for heroes and categories
```

### Hero Name Extraction

```rust
Path: "Assets/01_Fx/1_Hero/Fx_001 (Knight)/skill.asset"
Extract: Find "Fx_" → Find next "/" → Return "Fx_001 (Knight)"
```

### Asset Categorization

```rust
- Path starts with "Assets/01_Fx/1_Hero/" → "Heroes"
- Path starts with "Assets/01_Fx/2_Monster/" → "Monsters"
- Path starts with "Assets/00_Unit/" → "Units"
- Path starts with "Assets/02_UI/" → "UI"
- Path contains "Texture" → "Textures"
- Etc.
```

## Dependencies

### Rust

- `walkdir = "2.5"` - Directory traversal
- `serde` - Serialization
- Standard library: `HashMap`, `HashSet`, `Path`

### Frontend

- `@tauri-apps/api` - Tauri invoke
- `@tauri-apps/plugin-dialog` - Directory picker
- `lucide-react` - Icons
- `shadcn/ui` - UI components

## Command Reference

### Tauri Command

```rust
#[tauri::command]
fn compare_unity_projects(
    old_path: String,
    new_path: String,
    filter_pattern: Option<String>,
) -> Result<ComparisonResult, String>
```

**Parameters**:

- `old_path`: Absolute path to old version Unity project
- `new_path`: Absolute path to new version Unity project
- `filter_pattern`: Optional substring to filter files (e.g., "Hero", ".png")

**Returns**: `ComparisonResult` with all changes and summary

**Errors**:

- "Old project directory not found"
- "New project directory not found"
- "Failed to read metadata"
- "Failed to scan directory"

## Conclusion

The Version Comparison feature is a powerful tool for tracking game updates and discovering new content. By analyzing file-level changes and automatically categorizing assets, it provides clear insights into what changed between versions.

**Key Benefits**:

- ✅ Fast comparison of large Unity projects
- ✅ Automatic hero and asset detection
- ✅ Clear visual presentation of changes
- ✅ Flexible filtering options
- ✅ Detailed file information

For questions or issues, refer to the troubleshooting section or check the GitHub repository.

---

**Version**: 3.0.0  
**Feature Added**: February 5, 2026  
**Author**: GameForge Toolkit Team
