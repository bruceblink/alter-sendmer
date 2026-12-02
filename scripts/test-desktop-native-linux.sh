#!/usr/bin/env bash
# Run actual GUI workflows on a private display and D-Bus session. No service is
# registered, and timeout owns the complete process group as a final bound.
set -euo pipefail

script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
repo_root=$(cd -- "$script_dir/.." && pwd)
if [[ ${1:-} == --help || $# -gt 3 ]]; then
    echo "Usage: $0 [fresh-output-directory] [native-binary] [--capture-pages]"
    exit 0
fi
output=${1:-"$repo_root/artifacts/native-functional-linux"}
binary=${2:-"$repo_root/target/debug/alter-sendmer"}
runner=test-desktop-native.py
if [[ ${3:-} == --capture-pages ]]; then
    runner=capture-native-pages.py
elif [[ -n ${3:-} ]]; then
    echo 'Unsupported native acceptance mode.' >&2
    exit 2
fi
for dependency in /usr/bin/python3 Xvfb xvfb-run xauth xdotool xclip openbox import identify convert vulkaninfo dbus-run-session timeout; do
    command -v "$dependency" >/dev/null || { echo "Missing native acceptance dependency: $dependency" >&2; exit 2; }
done
/usr/bin/python3 -c 'import gi; gi.require_version("Atspi", "2.0"); from gi.repository import Atspi' || exit 2
[[ -x $binary ]] || { echo "Native binary is unavailable: $binary" >&2; exit 2; }
[[ ! -e $output ]] || { echo "Use a fresh evidence directory: $output" >&2; exit 2; }
mkdir -p -- "$output"
output=$(cd -- "$output" && pwd)
binary=$(/usr/bin/python3 -c 'from pathlib import Path; import sys; print(Path(sys.argv[1]).resolve())' "$binary")
desktop_profile=$(mktemp -d -t alter-sendmer-desktop.XXXXXXXX)
acceptance_pid=''

cleanup() {
    local result=$?
    trap - EXIT INT TERM
    if [[ -n $acceptance_pid ]] && kill -0 "$acceptance_pid" 2>/dev/null; then
        kill -TERM "$acceptance_pid" 2>/dev/null || true
        wait "$acceptance_pid" 2>/dev/null || true
    fi
    rm -rf -- "$desktop_profile"
    printf '%s\n' "$result" > "$output/acceptance-exit.txt"
    exit "$result"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

export XDG_CONFIG_HOME="$desktop_profile/config"
export XDG_DATA_HOME="$desktop_profile/data"
export XDG_CACHE_HOME="$desktop_profile/cache"
export XDG_STATE_HOME="$desktop_profile/state"
export XDG_RUNTIME_DIR="$desktop_profile/runtime"
mkdir -p "$XDG_CONFIG_HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME" "$XDG_STATE_HOME" "$XDG_RUNTIME_DIR"
chmod 700 "$XDG_RUNTIME_DIR"
shopt -s nullglob
icds=(/usr/share/vulkan/icd.d/lvp_icd*.json)
[[ ${#icds[@]} -gt 0 ]] || { echo 'Mesa lavapipe is unavailable.' >&2; exit 2; }
export VK_ICD_FILENAMES="${icds[0]}" LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe
export GPUI_X11_SCALE_FACTOR=1 GDK_SCALE=1 GDK_DPI_SCALE=1 GPUI_A11Y_ACTIVE=1
export ALTER_SENDMER_NATIVE_PRIVATE_SESSION=1
export XDG_SESSION_TYPE=x11 XDG_CURRENT_DESKTOP=GNOME GTK_A11Y=always NO_AT_BRIDGE=0
export RUST_BACKTRACE=1
unset WAYLAND_DISPLAY ALTER_SENDMER_PROFILE_DIR ALTER_SENDMER_WINDOW_SIZE

timeout --signal=TERM --kill-after=8s 840s \
    xvfb-run --auto-servernum --error-file="$output/xvfb.log" \
    --server-args='-screen 0 1920x1280x24 -nolisten tcp -dpi 96' \
    dbus-run-session -- /usr/bin/python3 "$script_dir/$runner" \
    "$output/results" --binary "$binary" > "$output/acceptance-launch.log" 2>&1 &
acceptance_pid=$!
result=0
wait "$acceptance_pid" || result=$?
acceptance_pid=''
cat -- "$output/acceptance-launch.log"
exit "$result"
