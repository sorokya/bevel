#!/usr/bin/env bash
# End-to-end smoke test of real windows with real (synthetic OS-level) input, run inside the
# container from Dockerfile. Usage: smoke.sh [x11|wayland|all]
#
# For each desktop: start it, run the hello example as native windows, click Increment three
# times and check that three messages reached `update`, drag the caption and check the window
# moved, save a screenshot, then close the window with its close button and check the app
# exits. Results go to target/linux-ui/ in the repository.
set -euo pipefail

which=${1:-all}
out=/src/target/linux-ui
mkdir -p "$out"
export RUST_LOG=bevel::dev=debug,bevel=info,wgpu=warn

echo "== building"
cargo build --quiet --locked --package hello --package wl-input
cargo test --quiet --locked --package bevel --package hello 2>&1 | grep -E "test result|FAILED|panicked" || true
app=$CARGO_TARGET_DIR/debug/hello

fail() { echo "FAIL ($desktop): $*" >&2; exit 1; }

# Waits up to 20 s for a command to succeed.
wait_for() {
    for _ in $(seq 1 200); do "$@" >/dev/null 2>&1 && return 0; sleep 0.1; done
    fail "timed out waiting for: $*"
}

dispatched() { grep -c "dispatched message" "$log" || true; }

# The hello form's metrics: 4 px border, 18 px caption + 1 px line; the Increment button is
# at (10, 40) in the client area, 75×23. Its center relative to the window:
button_x=$((4 + 10 + 37)); button_y=$((4 + 19 + 40 + 11))

x11() {
    desktop=x11
    export DISPLAY=:99
    Xvfb :99 -screen 0 1024x768x24 -nolisten tcp >"$out/xvfb.log" 2>&1 &
    wait_for xdpyinfo
    openbox >"$out/openbox.log" 2>&1 &
    sleep 0.5

    log=$out/x11.log
    "$app" >"$log" 2>&1 &
    pid=$!
    wait_for grep -q "first frame presented" "$log"
    wid=$(xdotool search --sync --name '^Hello$' | head -1)

    for _ in 1 2 3; do
        xdotool mousemove --window "$wid" $button_x $button_y click 1
        sleep 0.2
    done
    wait_for test "$(dispatched)" -eq 3
    echo "x11: 3 clicks -> $(dispatched) messages"

    eval "$(xdotool getwindowgeometry --shell "$wid")"
    local before_x=$X before_y=$Y
    # The window manager takes over the move after the press (_NET_WM_MOVERESIZE), so give
    # it a moment, then move in steps.
    xdotool mousemove --window "$wid" 60 10 mousedown 1 sleep 0.3 \
        mousemove_relative 40 30 sleep 0.1 mousemove_relative 40 30 sleep 0.1 \
        mousemove_relative 40 20 sleep 0.3 mouseup 1
    sleep 0.3
    eval "$(xdotool getwindowgeometry --shell "$wid")"
    [ "$X" -ne "$before_x" ] || [ "$Y" -ne "$before_y" ] \
        || fail "caption drag didn't move the window (still at $X,$Y)"
    echo "x11: caption drag moved the window from $before_x,$before_y to $X,$Y"

    import -window root "$out/x11.png"
    eval "$(xdotool getwindowgeometry --shell "$wid")"
    xdotool mousemove --window "$wid" $((WIDTH - 4 - 2 - 8)) $((4 + 2 + 7)) click 1
    wait_for bash -c "! kill -0 $pid"
    echo "x11: close button exited the app"
    kill %openbox %Xvfb 2>/dev/null || true
}

wayland() {
    desktop=wayland
    export XDG_RUNTIME_DIR=/tmp/xdg-$UID
    mkdir -p "$XDG_RUNTIME_DIR" && chmod 700 "$XDG_RUNTIME_DIR"
    cat >/tmp/sway.conf <<'CONF'
xwayland disable
output HEADLESS-1 resolution 1024x768 position 0 0
default_border none
focus_follows_mouse no
for_window [title=".*"] floating enable
seat * hide_cursor 0
CONF
    WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman \
        sway --config /tmp/sway.conf >"$out/sway.log" 2>&1 &
    wait_for bash -c 'ls "$XDG_RUNTIME_DIR"/wayland-* | grep -v lock'
    export WAYLAND_DISPLAY
    WAYLAND_DISPLAY=$(basename "$(ls "$XDG_RUNTIME_DIR"/wayland-* | grep -v lock | head -1)")
    export SWAYSOCK
    SWAYSOCK=$(ls "$XDG_RUNTIME_DIR"/sway-ipc.* | head -1)
    unset DISPLAY

    # A persistent virtual pointer (see tools/wl-input), started first so the app's seat has a
    # pointer from the beginning.
    coproc POINTER { "$CARGO_TARGET_DIR/debug/wl-input"; }
    pointer() { echo "$*" >&"${POINTER[1]}"; read -r -t 5 _ <&"${POINTER[0]}" || fail "wl-input: $*"; sleep 0.05; }

    log=$out/wayland.log
    "$app" >"$log" 2>&1 &
    pid=$!
    wait_for grep -q "first frame presented" "$log"
    rect() { swaymsg -t get_tree | jq -r '.. | objects | select(.name? == "Hello") | .rect | "\(.x) \(.y) \(.width)"' | head -1; }
    wait_for test -n "$(rect)"
    read -r wx wy ww <<<"$(rect)"

    for _ in 1 2 3; do
        pointer move $((wx + button_x)) $((wy + button_y))
        pointer click
        sleep 0.2
    done
    wait_for test "$(dispatched)" -eq 3
    echo "wayland: 3 clicks -> $(dispatched) messages"

    # The compositor runs the move after the press (xdg_toplevel.move).
    pointer move $((wx + 60)) $((wy + 10))
    pointer down
    sleep 0.3
    for step in 1 2 3; do pointer move $((wx + 60 + 40 * step)) $((wy + 10 + 25 * step)); done
    sleep 0.2
    pointer up
    sleep 0.3
    read -r mx my _ <<<"$(rect)"
    [ "$mx" -ne "$wx" ] || [ "$my" -ne "$wy" ] \
        || fail "caption drag didn't move the window (still at $mx,$my)"
    echo "wayland: caption drag moved the window from $wx,$wy to $mx,$my"
    read -r wx wy ww <<<"$(rect)"

    grim "$out/wayland.png"
    pointer move $((wx + ww - 4 - 2 - 8)) $((wy + 4 + 2 + 7))
    pointer click
    wait_for bash -c "! kill -0 $pid"
    echo "wayland: close button exited the app"
    swaymsg exit >/dev/null 2>&1 || true
}

case $which in
    x11) x11 ;;
    wayland) wayland ;;
    all) x11; wayland ;;
    *) echo "usage: $0 [x11|wayland|all]" >&2; exit 2 ;;
esac
echo "== passed ($which); screenshots and logs in target/linux-ui/"
