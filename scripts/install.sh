#!/usr/bin/env bash
# Automated Crash Center installer (from local repo or GitHub Releases).
set -euo pipefail

REPO="othniel-al/crash-center"
ARCH="amd64"

if [ -f "Cargo.toml" ] && grep -q '^name = "crash-center"' Cargo.toml; then
  echo "==> Installing Crash Center from local source..."
  ./scripts/install-build-deps.sh
  if [ -f "$HOME/.cargo/env" ]; then
    # shellcheck disable=SC1091
    . "$HOME/.cargo/env"
  fi
  make deb
  DEB_FILE="$(ls -1t target/debian/crash-center_*_${ARCH}.deb | head -n 1)"
  echo "==> Installing package $DEB_FILE..."
  sudo apt-get install -y "./$DEB_FILE"
  echo "==> Done! Run 'crash-center' or open System -> Crash Center from the menu."
  exit 0
fi

echo "==> Downloading latest release from GitHub ($REPO)..."
if ! command -v curl >/dev/null 2>&1; then
  sudo apt-get update && sudo apt-get install -y curl
fi

DEB_URL="$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" \
  | grep -Eo "https://[^\"]+crash-center_[^\"]+_${ARCH}\.deb" \
  | head -n 1 || true)"

if [ -z "$DEB_URL" ]; then
  echo "Failed to find a .deb asset in the latest release at https://github.com/${REPO}/releases" >&2
  echo "Make sure REPO in scripts/install.sh is set to your GitHub username and a v* release exists." >&2
  exit 1
fi

TMP_DEB="$(mktemp --suffix=.deb)"
trap 'rm -f "$TMP_DEB"' EXIT
curl -fsSL "$DEB_URL" -o "$TMP_DEB"

echo "==> Installing Crash Center..."
sudo apt-get update
sudo apt-get install -y "$TMP_DEB"
echo "==> Done! Run 'crash-center' or open System -> Crash Center from the menu."
