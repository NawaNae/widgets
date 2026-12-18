#!/usr/bin/env bash
# WSL2 Linux display & compositor test harness for Taiwan Widget Suite.
# Compiles into WSL ext4 ($HOME/.cache/widgets-linux-target) so Windows target/ is untouched.
#
# Usage:
#   ./scripts/wsl-linux-test.sh setup
#   ./scripts/wsl-linux-test.sh build
#   ./scripts/wsl-linux-test.sh [xfwm4|picom|wslg|weston] [--sw] [--no-dmabuf] [--inspector] [--dev] [--bg FILE]

set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/.." && pwd)"
TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/.cache/widgets-linux-target}"
BIN_PATH="$TARGET_DIR/debug/taiwan-weather-widget"
XEPHYR_DISPLAY="${XEPHYR_DISPLAY:-:2}"
SCREEN_SIZE="${SCREEN_SIZE:-1280x800}"

MODE="xfwm4"
SW_RENDER=0
NO_DMABUF=0
INSPECTOR=0
DEV_MODE=0
BG_IMAGE=""

if [[ $# -gt 0 && "${1:-}" != --* ]]; then
  MODE="$1"
  shift
fi

while [[ $# -gt 0 ]]; do
  case "$1" in
    --sw) SW_RENDER=1; NO_DMABUF=1 ;;
    --no-dmabuf) NO_DMABUF=1 ;;
    --inspector) INSPECTOR=1 ;;
    --dev) DEV_MODE=1 ;;
    --bg) BG_IMAGE="${2:-}"; shift ;;
    -h|--help)
      sed -n '2,9p' "$0"
      exit 0
      ;;
    *)
      echo "Unknown option: $1" >&2
      exit 1
      ;;
  esac
  shift
done

# Ensure cargo from rustup is in PATH when invoked from non-login shells.
if [[ -f "$HOME/.cargo/env" ]]; then
  # shellcheck disable=SC1091
  source "$HOME/.cargo/env"
fi

check_deps() {
  local extra=("$@")
  local missing=()
  for cmd in cargo pkg-config "${extra[@]}"; do
    command -v "$cmd" >/dev/null 2>&1 || missing+=("$cmd")
  done
  if command -v pkg-config >/dev/null 2>&1; then
    pkg-config --exists webkit2gtk-4.1 gtk+-3.0 2>/dev/null || missing+=("libwebkit2gtk-4.1-dev/libgtk-3-dev")
  fi
  if [[ ${#missing[@]} -gt 0 ]]; then
    echo "缺少相依套件：${missing[*]}" >&2
    echo "請先執行：./scripts/wsl-linux-test.sh setup" >&2
    exit 1
  fi
}

do_setup() {
  echo "==> [1/2] 安裝 Tauri Linux (WebKitGTK 4.1) 與巢狀桌面測試工具..."
  sudo apt-get update
  sudo apt-get install -y \
    build-essential pkg-config curl file libssl-dev \
    libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev \
    librsvg2-dev libxdo-dev \
    xserver-xephyr x11-xserver-utils xfwm4 openbox picom feh weston

  if ! command -v cargo >/dev/null 2>&1; then
    echo "==> [2/2] 安裝 Linux 版 Rust (rustup)..."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
    # shellcheck disable=SC1091
    source "$HOME/.cargo/env"
  else
    echo "==> [2/2] Rust 已安裝：$(rustc --version)"
  fi

  echo ""
  echo "環境安裝完成！版本資訊："
  echo "  rustc:      $(rustc --version)"
  echo "  webkit2gtk: $(pkg-config --modversion webkit2gtk-4.1)"
  echo "  gtk3:       $(pkg-config --modversion gtk+-3.0)"
  echo "  xfwm4:      $(xfwm4 --version | head -n 1)"
}

do_build() {
  check_deps
  if [[ "$DEV_MODE" -eq 0 && ! -f "$REPO_ROOT/dist/index.html" ]]; then
    echo "找不到 dist/index.html，請先在 Windows 專案目錄執行 pnpm build。" >&2
    exit 1
  fi
  echo "==> 編譯 Linux 版執行檔 (CARGO_TARGET_DIR=$TARGET_DIR)..."
  mkdir -p "$TARGET_DIR"
  CARGO_TARGET_DIR="$TARGET_DIR" cargo build \
    --manifest-path "$REPO_ROOT/src-tauri/Cargo.toml"
  echo "==> 完成：$BIN_PATH"
}

make_test_wallpaper() {
  local out="/tmp/widgets-test-wallpaper.png"
  if [[ -f "$out" ]]; then
    echo "$out"
    return
  fi
  command -v python3 >/dev/null 2>&1 || return 0
  python3 - "$out" <<'PY'
import struct, sys, zlib

w, h = 640, 400
rows = []
for y in range(h):
    fy = y / (h - 1)
    row = bytearray([0])  # PNG filter type 0
    for x in range(w):
        fx = x / (w - 1)
        # Left half: bright vivid sunset/sky; right half: deep teal/purple; crisp grid + glowing orbs
        if fx < 0.5:
            r = int(70 + 175 * (1 - fy) + 40 * fx)
            g = int(130 + 95 * (1 - abs(fy - 0.35)))
            b = int(215 - 80 * fy)
        else:
            r = int(28 + 115 * (fx - 0.5) * 2)
            g = int(42 + 85 * (1 - fy))
            b = int(78 + 135 * fy)
        # High-contrast checkerboard stripes & grid so blur vs alpha-only is unmistakable
        if (x % 32 == 0) or (y % 32 == 0):
            r, g, b = min(255, r + 55), min(255, g + 55), min(255, b + 55)
        elif ((x // 32) + (y // 32)) % 2 == 0:
            r, g, b = max(0, r - 18), max(0, g - 18), max(0, b - 18)
        # Bright accent circles
        d1 = (x - 180) ** 2 + (y - 140) ** 2
        d2 = (x - 470) ** 2 + (y - 250) ** 2
        if d1 < 3600:
            r, g, b = 255, 195, 70
        elif d2 < 4200:
            r, g, b = 56, 210, 245
        row.extend((min(255, r), min(255, g), min(255, b)))
    rows.append(bytes(row))

def chunk(tag, data):
    return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xffffffff)

raw = b"".join(rows)
png = (
    b"\x89PNG\r\n\x1a\n"
    + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
    + chunk(b"IDAT", zlib.compress(raw, 6))
    + chunk(b"IEND", b"")
)
with open(sys.argv[1], "wb") as f:
    f.write(png)
PY
  echo "$out"
}

wait_x_display() {
  local disp="$1"
  for _ in $(seq 1 40); do
    if DISPLAY="$disp" xset q >/dev/null 2>&1; then
      return 0
    fi
    sleep 0.15
  done
  echo "等待 Xephyr ($disp) 啟動逾時" >&2
  return 1
}

run_app() {
  local env_args=()
  [[ "$NO_DMABUF" -eq 1 ]] && env_args+=("WEBKIT_DISABLE_DMABUF_RENDERER=1")
  [[ "$SW_RENDER" -eq 1 ]] && env_args+=("LIBGL_ALWAYS_SOFTWARE=1")
  [[ "$INSPECTOR" -eq 1 ]] && env_args+=("WEBKIT_INSPECTOR_HTTP_SERVER=127.0.0.1:9222")

  echo "==> 啟動參數：MODE=$MODE SW_RENDER=$SW_RENDER NO_DMABUF=$NO_DMABUF DEV_MODE=$DEV_MODE"
  if [[ "$INSPECTOR" -eq 1 ]]; then
    echo "    WebKit Inspector: http://127.0.0.1:9222"
  fi

  if [[ "$DEV_MODE" -eq 1 ]]; then
    echo "    [DEV] 請確認 Windows 端已執行 pnpm dev -- --host (localhost:1420)"
    env ${env_args[@]+"${env_args[@]}"} CARGO_TARGET_DIR="$TARGET_DIR" \
      cargo run --no-default-features --manifest-path "$REPO_ROOT/src-tauri/Cargo.toml"
  else
    if [[ ! -x "$BIN_PATH" ]]; then
      do_build
    fi
    if [[ -z "${DBUS_SESSION_BUS_ADDRESS:-}" ]] && command -v dbus-run-session >/dev/null 2>&1; then
      env ${env_args[@]+"${env_args[@]}"} dbus-run-session -- "$BIN_PATH"
    else
      env ${env_args[@]+"${env_args[@]}"} "$BIN_PATH"
    fi
  fi
}

run_nested_x11() {
  local compositor="$1"
  if [[ "$compositor" == "xfwm4" ]]; then
    check_deps Xephyr xfwm4
  else
    check_deps Xephyr openbox picom
  fi
  if [[ -z "${DISPLAY:-}" && -z "${WAYLAND_DISPLAY:-}" ]]; then
    echo "找不到 WSLg DISPLAY / WAYLAND_DISPLAY，請確認 WSLg 正常運作。" >&2
    exit 1
  fi

  local pids=()
  cleanup() {
    for pid in "${pids[@]:-}"; do
      kill "$pid" 2>/dev/null || true
    done
  }
  trap cleanup EXIT INT TERM

  echo "==> 啟動 Xephyr ($XEPHYR_DISPLAY, $SCREEN_SIZE)..."
  Xephyr "$XEPHYR_DISPLAY" -screen "$SCREEN_SIZE" -ac -br -resizeable >/tmp/widgets-xephyr.log 2>&1 &
  pids+=($!)
  wait_x_display "$XEPHYR_DISPLAY"

  local wp="$BG_IMAGE"
  if [[ -z "$wp" ]]; then
    wp="$(make_test_wallpaper)"
  fi

  if [[ "$compositor" == "xfwm4" ]]; then
    echo "==> 啟動 XFCE 合成器 (xfwm4 --compositor=on) — 模擬香橙派 5 Max 預設桌面"
    DISPLAY="$XEPHYR_DISPLAY" xfwm4 --compositor=on >/tmp/widgets-xfwm4.log 2>&1 &
    pids+=($!)
  elif [[ "$compositor" == "picom" ]]; then
    echo "==> 啟動 openbox + picom (dual_kawase blur 對照組)"
    DISPLAY="$XEPHYR_DISPLAY" openbox >/tmp/widgets-openbox.log 2>&1 &
    pids+=($!)
    sleep 0.5
    DISPLAY="$XEPHYR_DISPLAY" picom --backend glx --blur-method dual_kawase --blur-strength 6 \
      >/tmp/widgets-picom.log 2>&1 &
    pids+=($!)
  fi
  sleep 0.8

  if command -v feh >/dev/null 2>&1 && [[ -f "$wp" ]]; then
    echo "==> 套用測試桌布：$wp"
    DISPLAY="$XEPHYR_DISPLAY" feh --no-fehbg --bg-scale "$wp" || true
  elif command -v xsetroot >/dev/null 2>&1; then
    DISPLAY="$XEPHYR_DISPLAY" xsetroot -solid "#1e3a5f" || true
  fi

  echo "==> 在 $XEPHYR_DISPLAY 中啟動小工具（關閉視窗或 Ctrl+C 結束測試）"
  DISPLAY="$XEPHYR_DISPLAY" GDK_BACKEND=x11 WAYLAND_DISPLAY="" run_app
}

run_nested_weston() {
  check_deps weston
  local sock="wayland-widgets-test"
  weston --socket="$sock" --width=1280 --height=800 >/tmp/widgets-weston.log 2>&1 &
  local wpid=$!
  trap 'kill "$wpid" 2>/dev/null || true' EXIT INT TERM
  sleep 1.5
  WAYLAND_DISPLAY="$sock" GDK_BACKEND=wayland run_app
}

case "$MODE" in
  setup) do_setup ;;
  build) do_build ;;
  xfwm4) run_nested_x11 xfwm4 ;;
  picom) run_nested_x11 picom ;;
  weston) run_nested_weston ;;
  wslg)
    check_deps
    GDK_BACKEND="${GDK_BACKEND:-x11}" run_app
    ;;
  *)
    echo "未知模式：$MODE（可用：setup | build | xfwm4 | picom | weston | wslg）" >&2
    exit 1
    ;;
esac
