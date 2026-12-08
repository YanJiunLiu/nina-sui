#!/usr/bin/env bash
set -euo pipefail

LABEL="com.nina-sui.bridge"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
BIN_PATH="$REPO_ROOT/target/release/nina-sui"
PLIST_DIR="$HOME/Library/LaunchAgents"
PLIST_PATH="$PLIST_DIR/$LABEL.plist"
LOG_DIR="$REPO_ROOT/.nina-sui"
LOG_FILE="$LOG_DIR/bridge.log"
PORT="${NINA_SUI_BRIDGE_PORT:-4174}"
UID_NUM="$(id -u)"

ensure_binary() {
  if [ ! -x "$BIN_PATH" ]; then
    echo "⚙️ 尚未編譯本機執行檔，正在執行 cargo build --release -p nina-sui-cli..."
    (cd "$REPO_ROOT" && cargo build --release -p nina-sui-cli)
  fi
}

write_plist() {
  mkdir -p "$PLIST_DIR" "$LOG_DIR"
  cat > "$PLIST_PATH" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>$LABEL</string>
  <key>ProgramArguments</key>
  <array>
    <string>$BIN_PATH</string>
    <string>bridge</string>
    <string>--port</string>
    <string>$PORT</string>
    <string>--repo</string>
    <string>$REPO_ROOT</string>
  </array>
  <key>WorkingDirectory</key>
  <string>$REPO_ROOT</string>
  <key>EnvironmentVariables</key>
  <dict>
    <key>HOME</key>
    <string>$HOME</string>
    <key>PATH</key>
    <string>$HOME/.gemini/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin</string>
  </dict>
  <key>RunAtLoad</key>
  <true/>
  <key>KeepAlive</key>
  <true/>
  <key>StandardOutPath</key>
  <string>$LOG_FILE</string>
  <key>StandardErrorPath</key>
  <string>$LOG_FILE</string>
</dict>
</plist>
EOF
}

cmd_install() {
  ensure_binary
  write_plist
  launchctl bootout "gui/$UID_NUM" "$PLIST_PATH" >/dev/null 2>&1 || true
  launchctl bootstrap "gui/$UID_NUM" "$PLIST_PATH"
  launchctl kickstart -k "gui/$UID_NUM/$LABEL" >/dev/null 2>&1 || true
  sleep 1
  if curl -sf "http://127.0.0.1:${PORT}/health" >/dev/null 2>&1; then
    echo "✅ nina-sui 本機 MCP Bridge 已設定開機自動常駐並啟動（http://127.0.0.1:${PORT}）"
    echo "   Plist: ${PLIST_PATH}"
    echo "   Log:   ${LOG_FILE}"
  else
    echo "⚠️ LaunchAgent 已載入，但健康檢查尚未回應；請檢查日誌：${LOG_FILE}"
    exit 1
  fi
}

cmd_ensure() {
  local health_json
  health_json="$(curl -sf "http://127.0.0.1:${PORT}/health" 2>/dev/null || true)"
  if [ -n "$health_json" ]; then
    local needs_restart="0"
    if ! printf '%s' "$health_json" | grep -q '"bridgeVersion":3'; then
      needs_restart="1"
    elif [ -x "$BIN_PATH" ]; then
      local disk_mtime
      local running_mtime
      disk_mtime="$(stat -f %m "$BIN_PATH" 2>/dev/null || echo 0)"
      running_mtime="$(printf '%s' "$health_json" | sed -n 's/.*"binaryMtimeSecs":\([0-9]*\).*/\1/p')"
      if [ -n "$running_mtime" ] && [ "$disk_mtime" -gt "$running_mtime" ]; then
        needs_restart="1"
      fi
    fi
    if [ "$needs_restart" = "0" ]; then
      echo "✅ nina-sui 本機 MCP Bridge 已在運行且為最新版本（http://127.0.0.1:${PORT}）"
      return 0
    fi
    echo "🔄 偵測到本機 MCP Bridge 版本較舊或執行檔已更新，正在自動重啟新版常駐服務..."
  fi
  cmd_install
}

cmd_uninstall() {
  launchctl bootout "gui/$UID_NUM" "$PLIST_PATH" >/dev/null 2>&1 || true
  rm -f "$PLIST_PATH"
  echo "✅ 已停用並移除 ${LABEL} LaunchAgent"
}

cmd_status() {
  if curl -sf "http://127.0.0.1:${PORT}/health" >/dev/null 2>&1; then
    echo "🟢 nina-sui 本機 MCP Bridge 運行中（http://127.0.0.1:${PORT}）"
    curl -s "http://127.0.0.1:${PORT}/health"
    echo ""
  else
    echo "⚪ nina-sui 本機 MCP Bridge 未運行"
    exit 1
  fi
}

case "${1:-ensure}" in
  install) cmd_install ;;
  ensure) cmd_ensure ;;
  uninstall) cmd_uninstall ;;
  status) cmd_status ;;
  *)
    echo "用法: $0 {install|ensure|status|uninstall}"
    exit 2
    ;;
esac
