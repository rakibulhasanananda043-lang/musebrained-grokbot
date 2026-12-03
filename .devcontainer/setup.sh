#!/bin/bash
# One-time setup when the codespace is created or rebuilt. Safe to run again.
# Installs: Rust, the agent CLI (Claude Code), Bot screens (Xvfb, Openbox,
# Chrome via agent-browser, voxl), then builds botd.
set -e
cd "$(dirname "$0")/.."

echo "== system packages"
sudo apt-get update -qq
sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -qq \
  xvfb openbox dbus-x11 x11-utils fonts-dejavu-core \
  pkg-config clang libx264-dev libyuv-dev libopus-dev python3-pil

echo "== rust"
if ! command -v cargo >/dev/null && [ ! -x "$HOME/.cargo/bin/cargo" ]; then
  curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
fi
. "$HOME/.cargo/env"

echo "== agent CLIs and browser"
npm install -g @anthropic-ai/claude-code @openai/codex @mariozechner/pi-coding-agent agent-browser esbuild
agent-browser install --with-deps || agent-browser install

echo "== cloudflared (public link that works on every phone)"
if ! command -v cloudflared >/dev/null; then
  curl -fsSL -o /tmp/cloudflared.deb https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-linux-amd64.deb
  sudo dpkg -i /tmp/cloudflared.deb && rm -f /tmp/cloudflared.deb
fi

echo "== voxl (streams each Bot's screen; github.com/tembo/voxl)"
command -v voxl >/dev/null || CARGO_BUILD_JOBS=2 cargo install voxl-server --no-default-features --locked

echo "== build botd"
# System Python: that's where apt installed Pillow (the image's default python3 differs).
/usr/bin/python3 make_icons.py web
CARGO_BUILD_JOBS=2 cargo build --release
echo "== setup done"
