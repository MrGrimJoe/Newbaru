#!/usr/bin/env bash
# Newbaru Linux installer.
#
# Counterpart to installer/newbaru-installer.iss (Inno Setup, Windows), and
# deliberately much simpler:
#   - No bundled Rust toolchain install. `nbaru build app` (the Tauri
#     packaging step) is Windows-only by design -- see
#     docs/ARCHITECTURE.md#building-on-linux -- so there is nothing on
#     Linux that needs a local Rust toolchain to work immediately the way
#     the Windows installer's silent rustup-init.exe run exists for.
#   - No registry-key VS Code detection (that's a Windows Credential/
#     Uninstall-key mechanism with no Linux equivalent) -- this script
#     just checks whether `code` is on PATH instead.
#   - The logo IS installed, the freedesktop way (per user, under
#     ~/.local/share): the launcher icon, a "Newbaru" menu entry, and the
#     .rz file-type icon. That is the Linux counterpart of the Windows
#     installer's shortcut icon and .rz file association. It only sets
#     icons; nothing is registered as a double-click handler.
#
# This script is meant to be run from inside the extracted
# newbaru-installer-linux.tar.gz (it expects `nbaru` and, optionally,
# `newbaru-extension.vsix` next to itself) -- not curled and piped blind.

set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" &>/dev/null && pwd)"
INSTALL_DIR="${NEWBARU_INSTALL_DIR:-$HOME/.local/share/nbaru}"
BIN_DIR="${NEWBARU_BIN_DIR:-$HOME/.local/bin}"

if [ ! -f "$SCRIPT_DIR/nbaru" ]; then
  echo "nbaru: couldn't find a 'nbaru' binary next to this script ($SCRIPT_DIR)." >&2
  echo "       Run this from inside the extracted newbaru-installer-linux.tar.gz." >&2
  exit 1
fi

echo "nbaru: installing to $INSTALL_DIR"
mkdir -p "$INSTALL_DIR" "$BIN_DIR"
install -m 755 "$SCRIPT_DIR/nbaru" "$INSTALL_DIR/nbaru"
ln -sf "$INSTALL_DIR/nbaru" "$BIN_DIR/nbaru"
[ -f "$SCRIPT_DIR/LICENSE.md" ] && cp "$SCRIPT_DIR/LICENSE.md" "$INSTALL_DIR/LICENSE.md"

# --- PATH ---
case ":${PATH:-}:" in
  *":$BIN_DIR:"*)
    : # already on PATH, nothing to do
    ;;
  *)
    case "$(basename "${SHELL:-}")" in
      zsh) shell_rc="$HOME/.zshrc" ;;
      bash) shell_rc="$HOME/.bashrc" ;;
      *) shell_rc="$HOME/.profile" ;;
    esac
    if ! grep -qsF "$BIN_DIR" "$shell_rc" 2>/dev/null; then
      {
        echo ""
        echo "# Added by the nbaru installer"
        echo "export PATH=\"$BIN_DIR:\$PATH\""
      } >>"$shell_rc"
      echo "nbaru: added $BIN_DIR to PATH in $shell_rc -- restart your shell, or run: source $shell_rc"
    fi
    ;;
esac

# --- logo: launcher icon, menu entry, .rz file-type icon ---
# Optional files: skipped quietly if this script is run without them, and
# never allowed to fail the install.
DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
if [ -d "$SCRIPT_DIR/icons" ]; then
  for icon in "$SCRIPT_DIR"/icons/newbaru-*.png; do
    [ -f "$icon" ] || continue
    size="${icon##*/newbaru-}"; size="${size%.png}"
    mkdir -p "$DATA_HOME/icons/hicolor/${size}x${size}/apps" "$DATA_HOME/icons/hicolor/${size}x${size}/mimetypes"
    cp "$icon" "$DATA_HOME/icons/hicolor/${size}x${size}/apps/newbaru.png"
    cp "$icon" "$DATA_HOME/icons/hicolor/${size}x${size}/mimetypes/text-x-newbaru.png"
  done
fi
if [ -f "$SCRIPT_DIR/newbaru.desktop" ]; then
  mkdir -p "$DATA_HOME/applications"
  # Point the launcher at the exact binary we just installed.
  sed "s|^Exec=.*|Exec=sh -c \"$BIN_DIR/nbaru --help; exec bash\"|" \
    "$SCRIPT_DIR/newbaru.desktop" >"$DATA_HOME/applications/newbaru.desktop"
fi
if [ -f "$SCRIPT_DIR/newbaru-mime.xml" ]; then
  mkdir -p "$DATA_HOME/mime/packages"
  cp "$SCRIPT_DIR/newbaru-mime.xml" "$DATA_HOME/mime/packages/newbaru.xml"
fi
command -v update-mime-database >/dev/null 2>&1 && update-mime-database "$DATA_HOME/mime" >/dev/null 2>&1 || true
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$DATA_HOME/applications" >/dev/null 2>&1 || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t -f "$DATA_HOME/icons/hicolor" >/dev/null 2>&1 || true

# --- optional VS Code extension ---
# Same .vsix the Windows installer offers -- see extension/README.md. The
# extension itself isn't Windows-specific, only the previous distribution
# path (Windows-only installer) was.
if [ -f "$SCRIPT_DIR/newbaru-extension.vsix" ]; then
  cp "$SCRIPT_DIR/newbaru-extension.vsix" "$INSTALL_DIR/newbaru-extension.vsix"
  if command -v code >/dev/null 2>&1; then
    read -r -p "nbaru: VS Code detected -- install the Newbaru extension too? [Y/n] " reply || reply=""
    case "$reply" in
      [nN]*)
        echo "nbaru: skipped. Install it later with: code --install-extension $INSTALL_DIR/newbaru-extension.vsix"
        ;;
      *)
        code --install-extension "$SCRIPT_DIR/newbaru-extension.vsix" ||
          echo "nbaru: extension install failed -- you can run this manually later: code --install-extension $INSTALL_DIR/newbaru-extension.vsix"
        ;;
    esac
  else
    echo "nbaru: VS Code not found on PATH -- install the extension later with: code --install-extension $INSTALL_DIR/newbaru-extension.vsix"
  fi
fi

echo ""
echo "nbaru: done. Run 'nbaru doctor' (after restarting your shell, if PATH was just updated) to check your setup."
