#!/usr/bin/env bash
# Run under xvfb-run. Keep the test detached from the user's Wayland session and data.
set -eu
root=$(mktemp -d)
env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET FATROCU_DATA_DIR="$root" "$1" &
pid=$!
trap 'kill "$pid" 2>/dev/null || :; wait "$pid" 2>/dev/null || :; rm -rf "$root"' EXIT
timeout 30 xdotool search --sync --onlyvisible --all --pid "$pid" --name Fatrocu
sleep 2
kill -0 "$pid"
