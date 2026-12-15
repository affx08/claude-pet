#!/bin/sh
# Installs the latest Claude Pet on macOS or Linux.
#   curl -fsSL https://raw.githubusercontent.com/affx08/claude-pet/main/install.sh | sh
#   curl -fsSL https://raw.githubusercontent.com/affx08/claude-pet/main/install.sh | sh -s -- uninstall
set -eu

REPO="affx08/claude-pet"
APP="Claude Pet"
BIN="$HOME/.local/bin/claude-pet"
DESKTOP="$HOME/.local/share/applications/claude-pet.desktop"
ICON="$HOME/.local/share/icons/hicolor/256x256/apps/claude-pet.png"

say() { printf '\033[1;38;2;217;119;87m==>\033[0m %s\n' "$*"; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }
need() { command -v "$1" >/dev/null 2>&1 || die "$1 is required"; }
sudo_() { if [ "$(id -u)" -eq 0 ]; then "$@"; else sudo "$@"; fi; }

os=$(uname -s)
arch=$(uname -m)

if [ "${1:-}" = "uninstall" ]; then
  case "$os" in
    Darwin) rm -rf "/Applications/$APP.app" && say "Removed /Applications/$APP.app" ;;
    *)
      if [ -f "$BIN" ]; then rm -f "$BIN" "$DESKTOP" "$ICON"; say "Removed the AppImage install"
      elif command -v dpkg >/dev/null 2>&1 && dpkg -s claude-pet >/dev/null 2>&1; then sudo_ apt-get remove -y claude-pet
      elif command -v rpm >/dev/null 2>&1 && rpm -q claude-pet >/dev/null 2>&1; then
        if command -v dnf >/dev/null 2>&1; then sudo_ dnf remove -y claude-pet; else sudo_ zypper --non-interactive remove claude-pet; fi
      else say "Claude Pet doesn't seem to be installed"; fi ;;
  esac
  say "Your Claude Code hooks are untouched. Remove them from the pet's menu first, or delete the 127.0.0.1:47823 entries in ~/.claude/settings.json."
  exit 0
fi

need curl
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT INT TERM

say "Finding the latest release"
assets=$(curl -fsSL "https://api.github.com/repos/$REPO/releases/latest" | grep -o '"browser_download_url": *"[^"]*"' | cut -d'"' -f4)
[ -n "$assets" ] || die "couldn't read the release list from GitHub (rate limited? try again in a minute)"
pick() { printf '%s\n' "$assets" | grep -E "$1" | grep -v -E 'claude-pet-(macos|linux|windows)' | head -n 1; }
fetch() { say "Downloading $(basename "$1")"; curl -fL --progress-bar -o "$2" "$1"; }

case "$os" in
  Darwin)
    case "$arch" in arm64) a=aarch64 ;; *) a=x64 ;; esac
    url=$(pick "_${a}\.dmg$"); [ -n "$url" ] || die "no macOS build for $arch"
    fetch "$url" "$tmp/pet.dmg"
    mnt=$(hdiutil attach -nobrowse -readonly "$tmp/pet.dmg" | awk -F'\t' 'END { print $NF }')
    rm -rf "/Applications/$APP.app"
    cp -R "$mnt/$APP.app" /Applications/
    hdiutil detach "$mnt" -quiet || true
    # the build isn't notarized yet; without this macOS refuses to open it
    xattr -dr com.apple.quarantine "/Applications/$APP.app" 2>/dev/null || true
    say "Installed to /Applications/$APP.app"
    open "/Applications/$APP.app"
    ;;
  Linux)
    case "$arch" in
      x86_64 | amd64) deb=amd64 rpm=x86_64 img=amd64 ;;
      aarch64 | arm64) deb=arm64 rpm=aarch64 img=aarch64 ;;
      *) die "no Linux build for $arch" ;;
    esac
    if command -v apt-get >/dev/null 2>&1 && [ -n "$(pick "_${deb}\.deb$")" ]; then
      fetch "$(pick "_${deb}\.deb$")" "$tmp/claude-pet.deb"
      sudo_ apt-get install -y "$tmp/claude-pet.deb"
    elif command -v dnf >/dev/null 2>&1 && [ -n "$(pick "\.${rpm}\.rpm$")" ]; then
      fetch "$(pick "\.${rpm}\.rpm$")" "$tmp/claude-pet.rpm"
      sudo_ dnf install -y "$tmp/claude-pet.rpm"
    elif command -v zypper >/dev/null 2>&1 && [ -n "$(pick "\.${rpm}\.rpm$")" ]; then
      fetch "$(pick "\.${rpm}\.rpm$")" "$tmp/claude-pet.rpm"
      sudo_ zypper --non-interactive install --allow-unsigned-rpm "$tmp/claude-pet.rpm"
    else
      # Arch, CachyOS, Void, NixOS-with-FHS and everything else: the AppImage, no root needed
      url=$(pick "_${img}\.AppImage$"); [ -n "$url" ] || die "no AppImage for $arch"
      mkdir -p "$(dirname "$BIN")" "$(dirname "$DESKTOP")" "$(dirname "$ICON")"
      fetch "$url" "$BIN"
      chmod +x "$BIN"
      curl -fsSL -o "$ICON" "https://raw.githubusercontent.com/$REPO/main/src-tauri/icons/128x128@2x.png" || true
      printf '[Desktop Entry]\nType=Application\nName=%s\nComment=Clawd, a desktop pet for Claude Code\nExec=%s\nIcon=claude-pet\nCategories=Utility;\nTerminal=false\n' "$APP" "$BIN" > "$DESKTOP"
      say "Installed to $BIN (and added it to your app menu)"
      if ! { ldconfig -p 2>/dev/null | grep -q 'libfuse\.so\.2'; }; then
        say "AppImages need FUSE 2. If it won't start, install it (Arch: sudo pacman -S fuse2, Ubuntu: sudo apt install libfuse2t64)"
      fi
      case ":$PATH:" in *":$HOME/.local/bin:"*) ;; *) say "Add ~/.local/bin to your PATH to run 'claude-pet' from a terminal" ;; esac
      # detach fully so closing this terminal doesn't take Clawd with it
      if command -v setsid >/dev/null 2>&1; then setsid "$BIN" >/dev/null 2>&1 < /dev/null & else nohup "$BIN" >/dev/null 2>&1 & fi
    fi
    ;;
  *) die "this script is for macOS and Linux. On Windows, run: irm https://raw.githubusercontent.com/$REPO/main/install.ps1 | iex" ;;
esac

say "Done. Right-click Clawd and choose \"Connect to Claude Code\"."
