#!/usr/bin/env bash
set -euo pipefail

# End-to-end iOS Simulator test + live Qwen4 verification runner for GodTerm iOS.
# Usage:
#   ./scripts/test-ios.sh            # Run xcodegen + unit tests + UI tests + demo screenshots
#   ./scripts/test-ios.sh --live     # Also connect Simulator to live local Mac GodTerm & capture real qwen4_demo screenshots

REAL_HOME="$(dscl . -read "/Users/$(id -un)" NFSHomeDirectory | awk '{print $2}')"
export HOME="$REAL_HOME"
export PATH="/usr/bin:/bin:/usr/sbin:/sbin:$PATH"

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
IOS_DIR="$REPO_ROOT/ios/GodTerm"
OUT_DIR="/tmp/godterm-ios-verify"
BUNDLE_ID="dev.godterm.ios"
RUN_LIVE=0

for arg in "$@"; do
  case "$arg" in
    --live) RUN_LIVE=1 ;;
  esac
done

mkdir -p "$OUT_DIR"

echo "==> Regenerating Xcode project via xcodegen"
cd "$IOS_DIR"
/opt/homebrew/bin/xcodegen generate

# Pick a booted iPhone simulator, or boot iPhone 17 Pro Max / first available iPhone
SIM_UDID="$(xcrun simctl list devices booted | grep -E 'iPhone' | head -n1 | sed -E 's/.*\(([0-9A-F-]+)\).*/\1/' || true)"
if [[ -z "$SIM_UDID" ]]; then
  SIM_UDID="$(xcrun simctl list devices available | grep -E 'iPhone 17 Pro Max|iPhone 17 Pro|iPhone' | head -n1 | sed -E 's/.*\(([0-9A-F-]+)\).*/\1/')"
  echo "==> Booting iOS Simulator $SIM_UDID"
  xcrun simctl boot "$SIM_UDID" || true
  xcrun simctl bootstatus "$SIM_UDID" -b
fi
echo "==> Using Simulator UDID: $SIM_UDID"

echo "==> Running GodTermTests + GodTermUITests on Simulator"
xcodebuild test \
  -project "$IOS_DIR/GodTerm.xcodeproj" \
  -scheme GodTerm \
  -destination "platform=iOS Simulator,id=$SIM_UDID" \
  -derivedDataPath "$OUT_DIR/DerivedData" \
  CODE_SIGNING_ALLOWED=NO \
  | tail -n 60

APP_PATH="$OUT_DIR/DerivedData/Build/Products/Debug-iphonesimulator/GodTerm.app"
xcrun simctl install "$SIM_UDID" "$APP_PATH"

capture_shot() {
  local name="$1"
  local wait_s="$2"
  shift 2
  xcrun simctl terminate "$SIM_UDID" "$BUNDLE_ID" 2>/dev/null || true
  xcrun simctl launch "$SIM_UDID" "$BUNDLE_ID" "$@" >/dev/null
  sleep "$wait_s"
  xcrun simctl io "$SIM_UDID" screenshot "$OUT_DIR/${name}.png" >/dev/null
  echo "  saved $OUT_DIR/${name}.png"
}

echo "==> Capturing Demo verification screenshots (Hub, Qwen4, Codex, OpenCode, Git, Sessions)"
capture_shot "demo-hub-working-15m" 3.5 -demo -filter working -timeframe 15m
capture_shot "demo-qwen4-chat" 3.5 -demo -open-tab qwen4_demo
capture_shot "demo-qwen4-options" 3.5 -demo -open-tab qwen4_demo -openQwenOptions
capture_shot "demo-codex-chat" 3.5 -demo -open-tab codex
capture_shot "demo-opencode-chat" 3.5 -demo -open-tab opencode
capture_shot "demo-sessions" 3.5 -demo -open-sessions

# Also verify iPad Split View if an iPad simulator is booted
IPAD_UDID="$(xcrun simctl list devices booted | grep -E 'iPad' | head -n1 | sed -E 's/.*\(([0-9A-F-]+)\).*/\1/' || true)"
if [[ -n "$IPAD_UDID" ]]; then
  echo "==> Capturing iPad Split View screenshot on $IPAD_UDID"
  xcrun simctl install "$IPAD_UDID" "$APP_PATH"
  xcrun simctl terminate "$IPAD_UDID" "$BUNDLE_ID" 2>/dev/null || true
  xcrun simctl launch "$IPAD_UDID" "$BUNDLE_ID" -demo -open-tab qwen4_demo >/dev/null
  sleep 4.0
  xcrun simctl io "$IPAD_UDID" screenshot "$OUT_DIR/ipad-split-qwen4.png" >/dev/null
  echo "  saved $OUT_DIR/ipad-split-qwen4.png"
fi

if [[ "$RUN_LIVE" -eq 1 ]]; then
  TOKEN_FILE="$REAL_HOME/.godterm/web-token"
  if [[ -f "$TOKEN_FILE" ]]; then
    TOKEN="$(tr -d '\r\n' < "$TOKEN_FILE")"
    PAIR_URL="http://127.0.0.1:7878/?token=${TOKEN}"
    echo "==> Capturing LIVE local Mac GodTerm + Qwen4 screenshots"
    capture_shot "live-hub-working-15m" 4.0 -connect "$PAIR_URL" -filter working -timeframe 15m
    capture_shot "live-qwen4-chat" 4.5 -connect "$PAIR_URL" -open-tab qwen
    capture_shot "live-qwen4-options" 4.5 -connect "$PAIR_URL" -open-tab qwen -openQwenOptions
    capture_shot "live-qwen4-terminal" 6.5 -connect "$PAIR_URL" -open-tab qwen -terminal
  else
    echo "WARNING: $TOKEN_FILE not found; skipping --live screenshots"
  fi
fi

echo "==> Done! Screenshots in $OUT_DIR:"
ls -lh "$OUT_DIR"/*.png
