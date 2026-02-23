# Maintainer: nowl <https://github.com/nowl-it>
pkgname=gameforge-toolkit-git
pkgver=0.1.0
pkgrel=1
pkgdesc="GameForge Toolkit - Multi-game Android asset management and analysis"
arch=('x86_64')
url="https://github.com/nowl-it/GameForge-Toolkit"
license=('MIT')
depends=('cairo' 'desktop-file-utils' 'gdk-pixbuf2' 'glib2' 'gtk4' 'hicolor-icon-theme' 'libadwaita' 'pango' 'webkitgtk-6.0' 'openssl')
makedepends=('git' 'openssl' 'cargo' 'pnpm' 'nodejs' 'rust')
provides=('gameforge-toolkit')
conflicts=('gameforge-toolkit' 'gameforge-toolkit-git')
install=com.nowl.gameforge-toolkit.install
source=("git+${url}.git#branch=main")
sha256sums=('SKIP')

pkgver() {
  cd GameForge-Toolkit
  ( set -o pipefail
    git describe --long --abbrev=7 2>/dev/null | sed 's/\([^-]*-g\)/r\1/;s/-/./g' ||
    printf "r%s.%s" "$(git rev-list --count HEAD)" "$(git rev-parse --short=7 HEAD)"
  )
}

prepare() {
  cd GameForge-Toolkit
  pnpm install
}

build() {
  cd GameForge-Toolkit
  pnpm tauri build -b deb
}

package() {
  cd GameForge-Toolkit
  install -Dm755 src-tauri/target/release/gameforge-toolkit "${pkgdir}/usr/bin/gameforge-toolkit"
  install -Dm644 src-tauri/icons/128x128.png "${pkgdir}/usr/share/icons/hicolor/128x128/apps/com.nowl.gameforge-toolkit.png"
  install -Dm644 src-tauri/icons/32x32.png "${pkgdir}/usr/share/icons/hicolor/32x32/apps/com.nowl.gameforge-toolkit.png"
}
