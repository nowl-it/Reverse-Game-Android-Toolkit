#!/usr/bin/env python3
"""
Build script to create standalone XML extractor executables.
This script is called by build.rs during Cargo build process.
"""

import os
import sys
import platform
import subprocess
from pathlib import Path


def get_target_info():
    """Detect current platform and return target triple + binary name"""
    system = platform.system().lower()
    machine = platform.machine().lower()

    if system == "linux":
        return "x86_64-unknown-linux-gnu", "extract_xml-x86_64-unknown-linux-gnu"
    elif system == "darwin":
        if machine == "arm64":
            return "aarch64-apple-darwin", "extract_xml-aarch64-apple-darwin"
        else:
            return "x86_64-apple-darwin", "extract_xml-x86_64-apple-darwin"
    elif system == "windows":
        return "x86_64-pc-windows-msvc", "extract_xml-x86_64-pc-windows-msvc.exe"
    else:
        raise RuntimeError(f"Unsupported platform: {system}")


def check_dependencies():
    """Check if PyInstaller and UnityPy are installed"""
    try:
        import PyInstaller
        print(f"✓ PyInstaller {PyInstaller.__version__} found")
    except ImportError:
        print("✗ PyInstaller not found, installing...")
        subprocess.run([sys.executable, "-m", "pip", "install", "pyinstaller"], check=True)

    try:
        import UnityPy
        print(f"✓ UnityPy {UnityPy.__version__} found")
    except ImportError:
        print("✗ UnityPy not found, installing...")
        subprocess.run([sys.executable, "-m", "pip", "install", "UnityPy"], check=True)


def build_extractor(src_script: Path, output_dir: Path, binary_name: str):
    """Build standalone executable using PyInstaller"""
    print(f"\n🔨 Building {binary_name}...")

    output_dir.mkdir(parents=True, exist_ok=True)

    # Create temporary work directory
    work_dir = output_dir.parent / "build" / "pyinstaller"
    work_dir.mkdir(parents=True, exist_ok=True)

    cmd = [
        "pyinstaller",
        "--onefile",
        "--clean",
        "--noconfirm",
        "--name", binary_name,
        "--distpath", str(output_dir),
        "--workpath", str(work_dir),
        "--specpath", str(work_dir),
        "--log-level", "WARN",
        "--hidden-import=UnityPy",
        "--hidden-import=UnityPy.classes",
        "--collect-all", "UnityPy",
        str(src_script),
    ]

    result = subprocess.run(cmd, capture_output=True, text=True)

    if result.returncode != 0:
        print(f"❌ Build failed:\n{result.stderr}")
        return False

    binary_path = output_dir / binary_name
    if binary_path.exists():
        size_mb = binary_path.stat().st_size / (1024 * 1024)
        print(f"✅ Built successfully: {binary_name} ({size_mb:.1f} MB)")
        return True
    else:
        print(f"❌ Binary not found: {binary_path}")
        return False


def main():
    """Main build function"""
    print("=" * 60)
    print("Building XML Extractor Bundle")
    print("=" * 60)

    # Get paths
    project_root = Path(__file__).parent.parent
    src_script = project_root / "src-tauri" / "src" / "utils" / "extract_xml.py"
    output_dir = project_root / "src-tauri" / "binaries"

    if not src_script.exists():
        print(f"❌ Source script not found: {src_script}")
        sys.exit(1)

    # Get target info
    target, binary_name = get_target_info()
    print(f"\n🎯 Target: {target}")
    print(f"📄 Source: {src_script}")
    print(f"📂 Output: {output_dir / binary_name}")

    # Check dependencies
    print("\n📦 Checking dependencies...")
    check_dependencies()

    # Build
    success = build_extractor(src_script, output_dir, binary_name)

    # Cleanup
    work_dir = output_dir.parent / "build" / "pyinstaller"
    if work_dir.exists():
        import shutil
        shutil.rmtree(work_dir, ignore_errors=True)
        print("\n🧹 Cleaned up build artifacts")

    if success:
        print("\n✅ Build completed successfully!")
        print(f"\n💡 Binary location: {output_dir / binary_name}")
        return 0
    else:
        print("\n❌ Build failed")
        return 1


if __name__ == "__main__":
    sys.exit(main())
