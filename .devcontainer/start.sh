#!/bin/bash
# Starts the app every time the codespace starts (also safe to run by hand).
# Settings and the app password live in private/superbot.env, the Claude login
# in private/claude, the ChatGPT (Codex) login in private/codex and the Pi model
# list (models.json; API keys come from superbot.env) in private/pi. private/ is
# gitignored and survives rebuilds.
cd "$(dirname "$0")/.."
ROOT="$PWD"
ENV_FILE="$ROOT/private/superbot.env"
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"

# First start on a fresh codespace: make settings with a random password.
if [ ! -f "$ENV_FILE" ]; then
  umask 077
  mkdir -p "$ROOT/private"
  PASS=$(LC_ALL=C tr -dc 'A-Za-z0-9' < /dev/urandom | head -c 20)
  cat > "$ENV_FILE" <<EOF
HOST=0.0.0.0
PORT=3000
DEFAULT_HARNESS=claude
USER_NAME=Rakib
TZ=Asia/Dhaka
IS_SANDBOX=1
SCREENS=on
PRIMARY_BOT_NAME="Chief of Stuff"
AUTH_PASSWORD=$PASS
EOF
  echo "New app password saved in private/superbot.env"
fi

# The app needs its binary; build it if a rebuild wiped target/.
[ -x target/release/botd ] || CARGO_BUILD_JOBS=2 cargo build --release

pkill -f "target/release/botd" 2>/dev/null; sleep 1
set -a
. "$ENV_FILE"
WEB_DIR="$ROOT/web"
CLAUDE_CONFIG_DIR="$ROOT/private/claude"
CODEX_HOME="$ROOT/private/codex"
PI_CODING_AGENT_DIR="$ROOT/private/pi"
PATH="$HOME/.cargo/bin:$PATH"
set +a
mkdir -p "$CLAUDE_CONFIG_DIR" "$CODEX_HOME" "$PI_CODING_AGENT_DIR"
chmod -R go-rwx "$ROOT/private" # logins and keys: owner only
setsid nohup ./target/release/botd > /tmp/botd.log 2>&1 < /dev/null &

for _ in $(seq 1 30); do
  curl -s -o /dev/null http://localhost:3000/healthz && break
  sleep 1
done
echo "SuperBot: $(curl -s -o /dev/null -w 'healthz %{http_code}' http://localhost:3000/healthz)"

# Public link through a free Cloudflare quick tunnel (some phones can't open the
# github.dev port link). The address changes on every start; it's saved in
# private/public-url.txt.
if command -v cloudflared >/dev/null; then
  URL=""
  # Cloudflare rate-limits quick tunnels from busy cloud IPs (HTTP 429): retry a few times.
  for attempt in 1 2 3 4 5; do
    pkill -f "cloudflared tunnel" 2>/dev/null; sleep 1
    setsid nohup cloudflared tunnel --no-autoupdate --url http://localhost:3000 > /tmp/cloudflared.log 2>&1 < /dev/null &
    for _ in $(seq 1 30); do
      URL=$(grep -oE "https://[a-z0-9-]+\.trycloudflare\.com" /tmp/cloudflared.log | head -1)
      [ -n "$URL" ] && break
      grep -q "provisioning failed" /tmp/cloudflared.log && break
      sleep 1
    done
    [ -n "$URL" ] && break
    sleep $((attempt * 20))
  done
  if [ -n "$URL" ]; then
    echo "$URL" > "$ROOT/private/public-url.txt"
    echo "Public link: $URL"
  else
    echo "Cloudflare tunnel didn't start; see /tmp/cloudflared.log"
  fi
fi

# Make the app link public. Uses the codespace's own token; if GitHub doesn't
# allow it, set port 3000 to Public once in the PORTS tab.
if [ -n "$CODESPACE_NAME" ] && [ -n "$GITHUB_TOKEN" ]; then
  GH_TOKEN="$GITHUB_TOKEN" gh codespace ports visibility 3000:public -c "$CODESPACE_NAME" >/dev/null 2>&1 \
    && echo "Port 3000 is public" || echo "Couldn't make port 3000 public automatically"
fi
exit 0
