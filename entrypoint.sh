#!/bin/bash
set -e

# Claude Code credentials, injected as an HF Space secret.
if [ -n "$CLAUDE_CREDENTIALS_JSON" ]; then
  mkdir -p "$HOME/.claude"
  printf '%s' "$CLAUDE_CREDENTIALS_JSON" > "$HOME/.claude/.credentials.json"
  chmod 600 "$HOME/.claude/.credentials.json"
fi

export HOST=0.0.0.0
export PORT="${PORT:-7860}"
export WEB_DIR=/app/web
export DEFAULT_HARNESS=claude
export USER_NAME=Rakib
export TZ=Asia/Dhaka
export IS_SANDBOX=1
export SCREENS=off
export PRIMARY_BOT_NAME="Chief of Stuff"
# AUTH_PASSWORD is provided by the environment (HF secret). Not set here.

cd /app
exec /app/botd
