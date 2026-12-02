#!/usr/bin/env bash
# Captures Solar's key screens on Linux, the same way every run.
#
#   tests/visual/capture.sh path/to/solar OUT_DIR
#
# Runs on its own Xvfb display (software Vulkan, lavapipe) with fresh data, a
# fixed screen size, reduced motion and a scripted Claude, then writes:
#   session.png                 a session with one finished reply, bar open
#   session-barre-repliee.png   the same, bar collapsed into icons
#   attente-barre-ouverte.png   a Mono waiting for an answer, bar open
#   attente-barre-repliee.png   the same, bar collapsed
#   reglages.png                Settings
# Needs Xvfb, ImageMagick (import), python3, libXtst.
set -euo pipefail

app=$(realpath "$1")
out=$(mkdir -p "$2" && realpath "$2")
here=$(cd "$(dirname "$0")" && pwd)
drive="python3 $here/xdrive.py"
work=$(mktemp -d "${TMPDIR:-/tmp}/solar-visual.XXXXXX")
display=${VISUAL_DISPLAY:-:97}
# Seconds a screen gets to settle after its last change.
settle=${VISUAL_SETTLE:-3}
# Times shown in the app (a reply's hour, "Today") come from a fixed clock:
# libfaketime (apt install faketime) starts the wall clock at the same instant
# every run. Timers keep the real monotonic clock.
faketime_lib=${FAKETIME_LIB:-/usr/lib/x86_64-linux-gnu/faketime/libfaketimeMT.so.1}
[ -e "$faketime_lib" ] || { echo "libfaketime not found at $faketime_lib" >&2; exit 1; }

Xvfb "$display" -screen 0 1512x982x24 -nolisten tcp >"$work/xvfb.log" 2>&1 &
xvfb=$!
pids=()
cleanup() {
    for pid in "${pids[@]}"; do kill "$pid" 2>/dev/null || true; done
    kill "$xvfb" 2>/dev/null || true
}
trap cleanup EXIT
export DISPLAY=$display
for _ in $(seq 50); do xdpyinfo >/dev/null 2>&1 && break; sleep 0.1; done

# The project's icon colour and mascot derive from its path: keep it fixed.
project=/tmp/solar-visual-project
rm -rf "$project" && mkdir -p "$project"

# One isolated run of the app: its own home, data and project, nothing read
# from the machine's accounts or settings.
launch() { # name, app arguments...
    local name=$1; shift
    local dir="$work/$name"
    mkdir -p "$dir/home" "$dir/data"
    (
        cd "$project"
        export HOME="$dir/home" XDG_CONFIG_HOME="$dir/home/.config" XDG_DATA_HOME="$dir/home/.local/share" \
            XDG_CACHE_HOME="$dir/home/.cache" SOLAR_NATIVE_DATA_DIR="$dir/data" \
            SOLAR_CLAUDE_BINARY="$here/fake-claude-visual.py" VISUAL_DONE="$dir/done" \
            SOLAR_REDUCE_MOTION=1 TZ=UTC LANG=en_US.UTF-8 LC_ALL=en_US.UTF-8 \
            LD_PRELOAD="$faketime_lib${LD_PRELOAD:+:$LD_PRELOAD}" FAKETIME="@2026-06-01 10:00:00" \
            FAKETIME_DONT_FAKE_MONOTONIC=1
        exec "$app" --dev-data --cwd "$project" "$@"
    ) >"$dir/app.log" 2>&1 &
    pids+=($!)
    run_dir=$dir
}

wait_for() { # file, seconds
    for _ in $(seq $(($2 * 10))); do [ -e "$1" ] && return 0; sleep 0.1; done
    echo "Timed out waiting for $1" >&2
    return 1
}

shot() { # name
    $drive park
    sleep "$settle"
    import -window root "$out/$1.png"
}

stop() {
    kill "${pids[-1]}" 2>/dev/null || true
    wait "${pids[-1]}" 2>/dev/null || true
    unset 'pids[-1]'
}

# 1. A session: the first chat sends one message by itself and gets a short reply.
SOLAR_PERF_PROMPT="Plan the settings screen" launch session
wait_for "$run_dir/done" 60
$drive focus
shot session
$drive key:ctrl+b
shot session-barre-repliee
# Settings, from the same window with the bar open again.
$drive key:ctrl+b sleep:1 key:ctrl+comma
shot reglages
stop

# 2. A Mono that asked a question and waits for the answer.
launch attente --monos-fixture 3 --open-mono --mono-asks "Ask me which folder to audit first."
wait_for "$run_dir/done" 60
$drive focus
shot attente-barre-ouverte
$drive key:ctrl+b
shot attente-barre-repliee
stop

echo "Captured $(ls "$out"/*.png | wc -l) screens in $out (logs: $work)"
