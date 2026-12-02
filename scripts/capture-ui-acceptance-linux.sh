#!/usr/bin/env bash
# Capture the real native window at the default and minimum supported sizes.
# This is a bounded rendering smoke test, not a transfer or input workflow test.
set -euo pipefail

script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
repo_root=$(cd -- "$script_dir/.." && pwd)

if [[ ${1:-} == --help || $# -gt 4 ]]; then
    echo "Usage: $0 [output-directory] [native-binary] [locale] [dark|light|system]"
    echo "Defaults: artifacts/native-linux, target/debug/alter-sendmer, zh-CN, dark"
    exit 0
fi

output=${1:-"$repo_root/artifacts/native-linux"}
binary=${2:-"$repo_root/target/debug/alter-sendmer"}
locale=${3:-zh-CN}
theme=${4:-dark}

if [[ $(uname -s) != Linux ]]; then
    echo "This capture script requires Linux." >&2
    exit 2
fi
for command in python3 Xvfb xvfb-run xauth xdotool import identify convert vulkaninfo dbus-run-session timeout; do
    if ! command -v "$command" >/dev/null 2>&1; then
        echo "Missing native capture dependency: $command" >&2
        exit 2
    fi
done
if [[ ! -x $binary || ! -f $repo_root/locales/$locale/common.json ]]; then
    echo "The native executable or requested locale is unavailable." >&2
    exit 2
fi
case $theme in dark|light|system) ;; *) echo "Unsupported theme: $theme" >&2; exit 2 ;; esac

mkdir -p -- "$output"
output=$(cd -- "$output" && pwd)
if [[ -e $output/capture-report.json || -e $output/capture-launch.log ]]; then
    echo "Use a fresh output directory so old evidence cannot be overwritten: $output" >&2
    exit 2
fi
binary=$(python3 -c 'from pathlib import Path; import sys; print(Path(sys.argv[1]).resolve())' "$binary")
profile=$(mktemp -d -t alter-sendmer-native.XXXXXXXX)
capture_pid=''

cleanup() {
    local result=$?
    trap - EXIT INT TERM
    if [[ -n $capture_pid ]] && kill -0 "$capture_pid" 2>/dev/null; then
        # GNU timeout forwards TERM to its isolated process group, including Xvfb.
        kill -TERM "$capture_pid" 2>/dev/null || true
        wait "$capture_pid" 2>/dev/null || true
    fi
    rm -rf -- "$profile"
    printf '%s\n' "$result" > "$output/capture-exit.txt"
    exit "$result"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

export XDG_CONFIG_HOME="$profile/config"
export XDG_DATA_HOME="$profile/data"
export XDG_CACHE_HOME="$profile/cache"
export XDG_STATE_HOME="$profile/state"
export XDG_RUNTIME_DIR="$profile/runtime"
export ALTER_SENDMER_PROFILE_DIR="$profile/app"
export ALTER_SENDMER_WINDOW_SIZE=1024x720
mkdir -p "$ALTER_SENDMER_PROFILE_DIR/config" "$XDG_CONFIG_HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME" \
    "$XDG_STATE_HOME" "$XDG_RUNTIME_DIR" "$profile/Downloads"
chmod 700 "$XDG_RUNTIME_DIR"
# Use the application-supported isolated profile, including downloads and recovery.
# Locale/theme readers compare the complete file, so do not append a newline.
printf '%s' "$locale" > "$ALTER_SENDMER_PROFILE_DIR/config/locale"
printf '%s' "$theme" > "$ALTER_SENDMER_PROFILE_DIR/config/theme"
printf 'XDG_DOWNLOAD_DIR="%s/Downloads"\n' "$profile" > "$XDG_CONFIG_HOME/user-dirs.dirs"

shopt -s nullglob
icd_candidates=(/usr/share/vulkan/icd.d/lvp_icd*.json)
if [[ ${#icd_candidates[@]} -eq 0 ]]; then
    echo "Mesa lavapipe ICD is unavailable; install mesa-vulkan-drivers." >&2
    exit 2
fi
export VK_ICD_FILENAMES="${icd_candidates[0]}"
export LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe
export GPUI_X11_SCALE_FACTOR=1 GDK_SCALE=1 GDK_DPI_SCALE=1
export XDG_SESSION_TYPE=x11 XDG_CURRENT_DESKTOP=GNOME
export RUST_BACKTRACE=1
unset WAYLAND_DISPLAY

# No window manager or HTTP server is needed. All processes live in this private
# display/session and the timeout process group. The helper also closes the app.
timeout --signal=TERM --kill-after=5s 120s \
    xvfb-run --auto-servernum --error-file="$output/xvfb.log" \
    --server-args='-screen 0 1440x1024x24 -nolisten tcp -dpi 96' \
    dbus-run-session -- python3 "$script_dir/capture-ui-acceptance-linux.py" \
    "$binary" "$output" "$locale" "$theme" "$repo_root" \
    > "$output/capture-launch.log" 2>&1 &
capture_pid=$!
result=0
wait "$capture_pid" || result=$?
capture_pid=''
cat -- "$output/capture-launch.log"
exit "$result"
