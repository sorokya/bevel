#!/usr/bin/env bash
# End-to-end smoke test of real windows with real (synthetic OS-level) input, run inside the
# container from Dockerfile. Usage: smoke.sh [x11|wayland|all]
#
# For each desktop: start it, run the smoke-app counter as native windows, click Increment
# three times and check that three messages reached `update`, drag the caption and check the
# window moved, save a screenshot, then close the window with its close button and check the
# app exits. Then run the gallery example and type into it with the OS keyboard: accelerators,
# text, the clipboard, Enter and Esc; then use its menus, which open popup windows: from the
# keyboard, with the mouse, and a right-click context menu. Results go to target/linux-ui/
# in the repository.
#
# BEVEL_SMOKE_ROOT (default /src), BEVEL_SMOKE_OUT (default $BEVEL_SMOKE_ROOT/target/linux-ui),
# BEVEL_SMOKE_DISPLAY (default :99) and BEVEL_SMOKE_RUNTIME_DIR (default /tmp/xdg-$UID) redirect
# the paths and desktop endpoints for a run outside the container.
set -euo pipefail

which=${1:-all}
root=${BEVEL_SMOKE_ROOT:-/src}
out=${BEVEL_SMOKE_OUT:-$root/target/linux-ui}
xdisplay=${BEVEL_SMOKE_DISPLAY:-:99}
runtime_dir=${BEVEL_SMOKE_RUNTIME_DIR:-/tmp/xdg-$UID}
cd "$root"
mkdir -p "$out"
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$root/target}
export RUST_LOG=${RUST_LOG:-bevel::dev=debug,bevel::platform::popups=debug,bevel=info,gallery=info,explorer=info,mapper=info,ide=info,workbench=info,wgpu=warn}
desktop=bootstrap

fail() { echo "FAIL ($desktop): $*" >&2; exit 1; }

echo "== building"
cargo build --quiet --locked --package smoke-app --package gallery --package explorer --package mapper --package ide --package workbench --package wl-input
if ! cargo test --quiet --locked --package bevel --package hello >"$out/tests.log" 2>&1; then
    grep -E "test result|FAILED|panicked|^error" "$out/tests.log" >&2 || true
    tail -n 40 "$out/tests.log" >&2 || true
    fail "the in-container tests failed (full log in $out/tests.log)"
fi
grep -E "test result|FAILED|panicked" "$out/tests.log" || true
app=$CARGO_TARGET_DIR/debug/smoke-app
gallery=$CARGO_TARGET_DIR/debug/gallery
explorer=$CARGO_TARGET_DIR/debug/explorer
mapper=$CARGO_TARGET_DIR/debug/mapper
ide=$CARGO_TARGET_DIR/debug/ide
workbench=$CARGO_TARGET_DIR/debug/workbench

# Explains a failed window search. The usual cause used to be the app not running, or its
# window existing but not being viewable (an X11 window mapped while the WM was still
# starting can stay unmapped forever), so print the app's own stderr, its state, the
# matching windows' map states and the window tree. xdotool's search output is printed too:
# an X error (BadWindow from a window dying mid-walk) makes it fail without finding one.
describe_window_failure() {
    local name=$1 id ids
    if [ -n "${pid:-}" ]; then
        if kill -0 "$pid" 2>/dev/null; then
            echo "--- no window matching $name: the app (pid $pid) is still running" >&2
        else
            echo "--- no window matching $name: the app (pid $pid) has exited" >&2
        fi
    fi
    echo "--- xdotool search --name $name (any map state):" >&2
    if ids=$(timeout 2 xdotool search --name "$name" 2>&1); then
        for id in $ids; do
            echo "  $id: $(xwininfo -id "$id" 2>/dev/null \
                | sed -n 's/^  *\(Map State: .*\)$/\1/p')" >&2
        done
    else
        echo "  failed: $ids" >&2
    fi
    if [ -n "${log:-}" ] && [ -f "$log" ]; then
        echo "--- the app's log ($log), last 30 lines:" >&2
        tail -n 30 "$log" >&2 || true
    fi
    echo "--- xwininfo -root -tree:" >&2
    xwininfo -root -tree 2>&1 | head -n 40 >&2 || true
}

# Finds a window by title. xdotool walks the window tree and an X window another client
# destroys at that moment (the previous app's frame, say) makes the walk fail with
# BadWindow, so retry rather than aborting the run.
find_window() {
    local name=$1 all wid
    for _ in $(seq 1 100); do
        # No --sync here: it would block forever if the window never appears. Each poll is
        # bounded, and the loop itself is the deadline (10 s at 0.1 s per attempt).
        if all=$(timeout 2 xdotool search --onlyvisible --name "$name" 2>/dev/null); then
            wid=${all%%$'\n'*}
            if [ -n "$wid" ]; then
                echo "$wid"
                return 0
            fi
        fi
        sleep 0.1
    done
    describe_window_failure "$name"
    fail "no window matching $name appeared"
}

# Ends the current app and reaps it, so its windows are gone before the next app's are
# looked up.
stop_app() {
    kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
}

# Waits up to 20 s for a command to succeed.
wait_for() {
    for _ in $(seq 1 200); do "$@" >/dev/null 2>&1 && return 0; sleep 0.1; done
    fail "timed out waiting for: $*"
}

# The `#rrggbb` color of pixel (x, y) in a PNG, from ImageMagick.
pixel_hex() {
    convert "$1" -crop "1x1+$2+$3" +repage -depth 8 txt:- 2>/dev/null \
        | sed -n 's/.*#\([0-9A-Fa-f]\{6\}\).*/\1/p' | head -n 1
}

# Fails unless the pixel at (x, y) in `$1` is the `#rrggbb` color `$4`.
expect_pixel() {
    local png=$1 x=$2 y=$3 want=$4 what=$5 got
    got=$(pixel_hex "$png" "$x" "$y")
    [ "${got,,}" = "${want,,}" ] \
        || fail "$what: pixel at $x,$y is #${got:-?}, expected #$want"
}

# Fails if the pixel at (x, y) in `$1` is the `#rrggbb` color `$4`.
expect_not_pixel() {
    local png=$1 x=$2 y=$3 avoid=$4 what=$5 got
    got=$(pixel_hex "$png" "$x" "$y")
    [ "${got,,}" != "${avoid,,}" ] \
        || fail "$what: pixel at $x,$y is #${got:-?}, expected anything but #$avoid"
}

dispatched() { grep -c "dispatched message" "$log" || true; }

# Waits for the ide to log its dock pushpin (window pixels) and sets pin_x/pin_y. The ide
# logs `dock pin <id> <x> <y>` under BEVEL_DOCK_PIN=1, so the smoke clicks the real button
# instead of a guessed point.
dock_pin() {
    wait_for grep -q "dock pin " "$log"
    local line
    line=$(sed -n 's/.*dock pin [a-z]* \([0-9][0-9]*\) \([0-9][0-9]*\).*/\1 \2/p' "$log" | tail -n 1)
    if [[ -z $line ]]; then
        fail "the ide logged no dock pin point (the line names the pane, x and y)"
    fi
    read -r pin_x pin_y <<<"$line"
    echo "$desktop: the dock pin is at $pin_x,$pin_y (window pixels)"
}

# Waits for the gallery to log a status line (its status bar text).
status() { wait_for grep -qF "gallery] $1" "$log"; echo "$desktop: keyboard -> \"$1\""; }

# Drives the gallery with the keyboard through `$1`, a function that sends keys: `keys
# alt+n`, `keys type Ada`, ... It needs the window to have the keyboard focus.
gallery_keys() {
    local keys=$1
    $keys alt+n                 # the Name label's accelerator focuses the Name box
    $keys type Ada
    status "Name: Ada"
    $keys alt+n                 # focusing by keyboard selects everything
    $keys ctrl+c
    $keys End
    $keys ctrl+v                # through the system clipboard (arboard)
    status "Name: AdaAda"
    $keys Return                # the default button
    status "Default was clicked."
    $keys alt+l                 # the Windows Classic radio button
    status "Scheme: Windows Classic"
    $keys alt+b                 # the Bold check box
    status "Bold: on"
    $keys space
    status "Bold: off"
    $keys Escape                # the cancel button
    status "Cancel was clicked."
}

# Drives the gallery's menus with `$1 x y` (left click), `$2 x y` (right click), `$3` (keys,
# as above) and `$4 name` (screenshot). Positions are relative to the window: frame 4 +
# caption 19, so the menu bar's "View" is at (49, 32) and its drop-down's second item,
# Windows Classic, at (69, 69).
gallery_menus() {
    local click=$1 right=$2 keys=$3 shot=$4
    # One call each: on Wayland every wtype run is a new keyboard, and the focus leaving
    # and coming back between two runs would close the menu (as switching apps does).
    $keys alt+v Return          # opens View with its first item highlighted, picks it
    status "Scheme: Windows Standard"
    $click 49 32
    sleep 0.3
    $shot menu
    $click 69 69
    status "Scheme: Windows Classic"
    $right 300 250
    status "Context menu at"
    sleep 0.3
    $shot context
    $keys Escape                # closes the context menu
    $keys alt+h End Return      # Help, then its last item (About)
    status "Bevel Gallery, bevel"
}

# Drives the gallery's theme selector with `$1` (keys) and `$2 name` (screenshot). The View
# menu's last item is Theme, so End then Right opens it; one Down picks XP, two pick Vista and
# Enter on the first item returns to Classic. Every step is one key run: on Wayland a new
# virtual keyboard between runs would close the menu.
gallery_themes() {
    local keys=$1 shot=$2
    # Alt alone enters the menu bar (Alt+V would hit the "&Vista" radio once the theme row
    # is visible), Right reaches View and Down opens it; End is Theme.
    $keys Alt_L Right Down End Right Down Return
    status "Theme: XP, scheme: Luna Blue"
    $shot xp
    $keys Alt_L Right Down Down Return     # the active theme's second scheme: Luna Olive Green
    status "Theme: XP, scheme: Luna Olive Green"
    $shot xp-olive
    $keys Alt_L Right Down End Right Down Down Return
    status "Theme: Vista, scheme: Aero Basic"
    $shot vista
    $keys Alt_L Right Down End Right Return # the first Theme item is Classic
    # Classic comes back with the scheme the keyboard run chose (Alt+L: Windows Classic).
    status "Theme: Classic, scheme: Windows Classic"
}

# Waits for the explorer to log a message it handled. On a timeout it reports what the app
# last logged and which window had the focus, so a lost key (no message at all) and a click
# that missed its popup can be told apart.
handled() { wait_for_message "the explorer never handled $1" "explorer] $1"; echo "$desktop: explorer -> $1"; }

# Waits until the log contains `$2` (a fixed string), printing diagnostics if it never does.
wait_for_message() {
    local what=$1 text=$2
    for _ in $(seq 1 200); do
        grep -qF "$text" "$log" && return 0
        sleep 0.1
    done
    describe_input_failure "$what"
    fail "$what"
}

# Explains a failed input wait: the app's last log lines, the focused window and the mapped
# popup windows. On X11 xdotool can ask; on Wayland sway's tree names the focused one.
describe_input_failure() {
    echo "--- $1" >&2
    case $desktop in
        x11)
            echo "--- focused window: $(timeout 2 xdotool getwindowfocus getwindowname 2>&1)" >&2
            local popups
            popups=$(timeout 2 xdotool search --onlyvisible --name '^popup$' 2>/dev/null | tr '\n' ' ')
            echo "--- mapped popup windows: ${popups:-none}" >&2
            ;;
        wayland)
            local focused
            focused=$(swaymsg -t get_tree 2>/dev/null \
                | jq -r '.. | objects | select(.focused? == true) | .name' 2>/dev/null | head -n 1)
            echo "--- focused window: ${focused:-none}" >&2
            ;;
    esac
    echo "--- the last 30 lines of $log:" >&2
    tail -n 30 "$log" >&2 || true
}

# Counts the popup windows bevel reports as shown. The line is written once the popup's own
# window exists, so waiting for one more is a readiness signal rather than a fixed sleep.
shown_popups() { grep -c "shown for " "$log" || true; }
shown_menus() { grep -c "shown for Menu(" "$log" || true; }

# Waits until the number of log lines matching `$1` exceeds `$2` (the count before the
# action that should show the popup).
more_shown() {
    local pattern=$1 before=$2 n
    for _ in $(seq 1 200); do
        n=$(grep -c "$pattern" "$log" || true)
        [ "$n" -gt "$before" ] && return 0
        sleep 0.1
    done
    describe_input_failure "no popup window was shown for $pattern (still $n lines)"
    fail "no popup window was shown for $pattern"
}

# Drives the explorer's address box, a context menu and its Options dialog with `$1 x y`
# (left click), `$2 x y` (right click), `$3` (keys) and `$4 name` (screenshot). Positions are relative to the window: the address box's
# arrow is at (618, 82), and the first row of its list, My Computer, at (300, 100).
# It also uses the desktop's `menu_new_folder` action and `dialog_ready` wait.
explorer_popups() {
    local click=$1 right=$2 keys=$3 shot=$4
    local shown
    shown=$(shown_popups)
    $click 618 82                       # opens the address list, a popup window
    more_shown "shown for " "$shown"
    $shot address
    $click 300 100                      # My Computer
    handled "Address(Some(0))"
    # In one run (see gallery_menus): the Address label's accelerator focuses the box,
    # Alt+Down opens the list, Down moves to the next row and Enter picks it.
    $keys alt+d alt+Down Down Return
    handled "Address(Some(1))"
    # A context menu near the bottom of the list reaches below the window (460 high): its
    # New Folder item works only if the menu is a window of its own there. Wait for that
    # window to be shown before clicking, and click it in its own coordinates.
    shown=$(shown_menus)
    $right 400 400
    handled "ContextMenu("
    more_shown "shown for Menu(" "$shown"
    $shot context
    menu_new_folder
    handled "NewFolder"
    $keys alt+v o                       # View, Options...: a modal dialog, centered
    handled "Options"
    dialog_ready Options
    $shot options
    $keys Escape                        # the dialog's Cancel button
    handled "OptionsDone(Cancel)"
}

# Waits for the mapper to log a line containing `$1`.
mapped() {
    wait_for bash -c 'grep -F "mapper] " "$1" | grep -qF "$2"' _ "$log" "$1"
    echo "$desktop: mapper -> $1"
}

# Drives the mapper with `$1 x y` (left click), `$2 x0 y0 x1 y1` (left drag), `$3 x0 y0 x1
# y1` (right drag), `$4 x y notches [h]` (wheel; with `h` the horizontal one, positive to
# the right), `$5` (keys) and `$6 name` (screenshot).
# Positions are relative to the window: the palette's Rock row is at (52, 180), the map
# view starts at (140, 43) with 32-pixel tiles, and the zoom track bar's first tick at
# (21, 372).
mapper_drive() {
    local click=$1 drag=$2 pan=$3 wheel=$4 keys=$5 shot=$6
    $click 52 180                       # Rock, on the palette Canvas
    $drag 476 379 572 379               # paints tiles (10, 10) to (13, 10) on the Viewport
    mapped "Painted to (13, 10)"
    $shot painted
    $pan 400 200 350 170                # the right button scrolls by the drag
    mapped "Panned to (50, 30)"
    $wheel 400 200 -1                   # a notch toward the user: 3 lines, 3 tiles down
    mapped "Wheel(-3)"
    $wheel 400 200 1 h                  # the horizontal wheel, to the right
    mapped "HorizontalWheel(3)"
    $click 21 372                       # the zoom track bar's groove: a page toward 100 %
    mapped "Zoom 100%"
    $keys ctrl+g                        # generates a map on a thread, behind a progress bar
    mapped "Generate"
    sleep 0.3
    $shot generating
    mapped "Generated(1, Map(96x72))"
    sleep 0.5                           # the dialog's window closes; focus returns
    $keys alt+v a                       # View, Animate Water: frames keep coming
    mapped "ToggleAnimate"
    sleep 1
    $shot animating
    # Exiting with the animation running, a task just finished and its 3-second status
    # hint timer pending: none of them may keep the app alive.
    $keys ctrl+o
    mapped "Loaded(Ok(Map(48x32)))"
    $keys alt+f x                       # File, Exit
    mapped "Exit"
    for _ in $(seq 1 20); do kill -0 "$pid" 2>/dev/null || break; sleep 0.1; done
    ! kill -0 "$pid" 2>/dev/null || fail "the mapper was still running 2 s after File, Exit"
    echo "$desktop: the mapper exited at once"
}

# The smoke-app form's metrics: 4 px border, 18 px caption + 1 px line; the Increment button
# is at (10, 40) in the client area, 75×23. Its center relative to the window:
button_x=$((4 + 10 + 37)); button_y=$((4 + 19 + 40 + 11))

x11() {
    desktop=x11
    export DISPLAY=$xdisplay
    unset WAYLAND_DISPLAY SWAYSOCK
    Xvfb "$DISPLAY" -screen 0 1024x768x24 -nolisten tcp >"$out/xvfb.log" 2>&1 &
    wait_for xdpyinfo
    # Wait until openbox has taken the root window over, rather than sleeping a fixed time.
    # A window that maps while openbox is still initializing can have its MapRequest dropped:
    # it stays unmapped for good, so xdotool (and --onlyvisible) never sees it. Openbox runs
    # a --startup command only after xqueue_listen() and its initial window scan, so the
    # marker below appears once it is safe to map windows. On a cold or loaded machine its
    # startup can outlast any fixed sleep; that was the intermittent first-step failure.
    rm -f "$out/wm-ready"
    openbox --startup "touch $out/wm-ready" >"$out/openbox.log" 2>&1 &
    wait_for test -f "$out/wm-ready"
    # A known desktop color, so the transparent caption corners can be told from black.
    # Set it after openbox starts: openbox replaces the root background with its own.
    xsetroot -solid '#008080'

    log=$out/x11.log
    "$app" >"$log" 2>&1 &
    pid=$!
    wait_for grep -q "first frame presented" "$log"
    wid=$(find_window '^Hello$')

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

    log=$out/x11-gallery.log
    "$gallery" >"$log" 2>&1 &
    pid=$!
    wait_for grep -q "first frame presented" "$log"
    wid=$(find_window '^Bevel Gallery$')
    timeout 10 xdotool windowactivate --sync "$wid"
    x11_keys() {
        if [ "$1" = type ]; then xdotool type --delay 30 "$2"; else xdotool key "$@"; fi
        sleep 0.1
    }
    gallery_keys x11_keys
    import -window root "$out/x11-gallery.png"
    x11_click() { xdotool mousemove --window "$wid" "$1" "$2" click 1; sleep 0.1; }
    x11_right() { xdotool mousemove --window "$wid" "$1" "$2" click 3; sleep 0.1; }
    # The XP and Vista captions have rounded top corners; on this non-composited Xvfb desktop
    # the SHAPE bounding region must leave those corner pixels showing the #008080 root, not
    # black (before the shape fix they were black on Xvfb). Classic clears the shape again.
    check_rounded_corners() {
        local name=$1
        eval "$(xdotool getwindowgeometry --shell "$wid")"
        expect_pixel "$out/x11-gallery-$name.png" "$X" "$Y" "008080" \
            "the $name gallery window's top-left corner shows the desktop"
        expect_pixel "$out/x11-gallery-$name.png" "$((X + WIDTH - 1))" "$Y" "008080" \
            "the $name gallery window's top-right corner shows the desktop"
        expect_not_pixel "$out/x11-gallery-$name.png" "$((X + 12))" "$((Y + 4))" "008080" \
            "the $name gallery window's opaque caption stays inside the shape"
    }
    x11_shot() {
        import -window root "$out/x11-gallery-$1.png"
        case $1 in
            xp | vista) check_rounded_corners "$1" ;;
        esac
    }
    gallery_themes x11_keys x11_shot
    import -window root "$out/x11-gallery-classic-after-themes.png"
    eval "$(xdotool getwindowgeometry --shell "$wid")"
    expect_not_pixel "$out/x11-gallery-classic-after-themes.png" "$X" "$Y" "008080" \
        "Classic clears the XP/Vista shape"
    gallery_menus x11_click x11_right x11_keys x11_shot
    stop_app

    log=$out/x11-ide.log
    BEVEL_DOCK_PIN=1 "$ide" >"$log" 2>&1 &
    pid=$!
    wait_for grep -q "first frame presented" "$log"
    wid=$(find_window '^Bevel Studio')
    timeout 10 xdotool windowactivate --sync "$wid"
    eval "$(xdotool getwindowgeometry --shell "$wid")"
    main_x=$X
    main_y=$Y
    # Status bar focus, then View → Float Active Pane (its Ctrl+Shift+F shortcut).
    xdotool mousemove --window "$wid" 600 749 click 1
    sleep 0.2
    x11_keys ctrl+shift+f
    float=$(find_window '^Object Inspector$')
    echo "x11: floating a dock pane opened a native tool window"
    import -window root "$out/x11-ide-floating.png"
    # Drag its title bar over the main window's center: the caption drag maps across
    # windows and the release re-docks the pane.
    eval "$(xdotool getwindowgeometry --shell "$float")"
    float_x=$X
    float_y=$Y
    echo "x11: floating window at $float_x,$float_y (main at $main_x,$main_y)"
    xdotool mousemove --window "$float" 30 8
    xdotool mousedown 1
    sleep 0.3
    for step in 1 2 3 4; do
        xdotool mousemove $((float_x + 30 + (main_x + 520 - float_x - 30) * step / 4)) \
            $((float_y + 8 + (main_y + 400 - float_y - 8) * step / 4))
        sleep 0.1
    done
    sleep 0.2
    xdotool mouseup 1
    wait_for bash -c "! xdotool search --name '^Object Inspector$' | grep -q ."
    echo "x11: dragging the floating title bar over the host re-docked the pane"
    # Pin the active left pane; hovering its edge tab slides the flyout out. The ide logs
    # the button's real window point under BEVEL_DOCK_PIN, so this is not a guessed one.
    dock_pin
    xdotool mousemove --window "$wid" "$pin_x" "$pin_y" click 1
    wait_for grep -q "dock pane.*auto-hidden" "$log"
    sleep 0.4
    import -window root "$out/x11-ide-autohide.png"
    xdotool mousemove --window "$wid" 20 170
    sleep 0.8
    import -window root "$out/x11-ide-flyout.png"
    echo "x11: the pin auto-hid the pane and its tab opened a flyout"
    stop_app

    log=$out/x11-workbench.log
    "$workbench" >"$log" 2>&1 &
    pid=$!
    wait_for grep -q "first frame presented" "$log"
    wid=$(find_window '^Bevel Workbench')
    timeout 10 xdotool windowactivate --sync "$wid"
    x11_keys alt+b Return
    wait_for grep -q "Build succeeded" "$log"
    echo "x11: the workbench built from its Build menu"
    import -window root "$out/x11-workbench.png"
    stop_app

    log=$out/x11-explorer.log
    "$explorer" >"$log" 2>&1 &
    pid=$!
    wait_for grep -q "first frame presented" "$log"
    wid=$(find_window '^Exploring')
    timeout 10 xdotool windowactivate --sync "$wid"
    # Keep the context menu on screen: Openbox may cascade the window low enough that the
    # popup's lower items (New Folder) are below the 1024×768 display.
    xdotool windowmove --sync "$wid" 0 0
    eval "$(xdotool getwindowgeometry --shell "$wid")"
    x11_shot() { import -window root "$out/x11-explorer-$1.png"; }
    # Popup windows are titled "popup" and override-redirect. Click New Folder in the
    # popup's own coordinates (50 px in, 122 px down): a window-relative point misses when
    # the window is placed low enough that the menu has to flip up.
    menu_new_folder() {
        local popup
        popup=$(find_window '^popup$')
        xdotool mousemove --window "$popup" 50 122 click 1
        sleep 0.1
    }
    # Modal dialogs are their own windows; wait until the explorer's is mapped and focused.
    dialog_ready() {
        local dialog
        dialog=$(find_window "^$1\$")
        timeout 10 xdotool windowactivate --sync "$dialog"
    }
    explorer_popups x11_click x11_right x11_keys x11_shot
    stop_app

    log=$out/x11-mapper.log
    "$mapper" >"$log" 2>&1 &
    pid=$!
    wait_for grep -q "first frame presented" "$log"
    wid=$(find_window '^Mapper')
    timeout 10 xdotool windowactivate --sync "$wid"
    x11_drag() {
        xdotool mousemove --window "$wid" "$1" "$2" mousedown "${5:-1}"
        sleep 0.1
        for step in 1 2 3 4; do
            xdotool mousemove --window "$wid" $(($1 + ($3 - $1) * step / 4)) $(($2 + ($4 - $2) * step / 4))
            sleep 0.05
        done
        xdotool mouseup "${5:-1}"
        sleep 0.1
    }
    x11_pan() { x11_drag "$@" 3; }
    x11_wheel() {
        local button=4 count=$3
        if [ "$count" -lt 0 ]; then button=5; count=$((-count)); fi
        # Buttons 6 and 7 are the horizontal wheel, left and right.
        if [ "${4:-}" = h ]; then button=$((button == 4 ? 7 : 6)); fi
        xdotool mousemove --window "$wid" "$1" "$2" click --repeat "$count" "$button"
        sleep 0.1
    }
    x11_shot() { import -window root "$out/x11-mapper-$1.png"; }
    mapper_drive x11_click x11_drag x11_pan x11_wheel x11_keys x11_shot
    kill %openbox %Xvfb 2>/dev/null || true
}

wayland() {
    desktop=wayland
    export XDG_RUNTIME_DIR=$runtime_dir
    mkdir -p "$XDG_RUNTIME_DIR" && chmod 700 "$XDG_RUNTIME_DIR"
    cat >"$out/sway.conf" <<'CONF'
xwayland disable
output HEADLESS-1 resolution 1024x768 position 0 0
default_border none
focus_follows_mouse no
for_window [title=".*"] floating enable
seat * hide_cursor 0
CONF
    WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman \
        sway --config "$out/sway.conf" >"$out/sway.log" 2>&1 &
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
    rect() { swaymsg -t get_tree | jq -r --arg name "${1:-Hello}" '.. | objects | select(.name? == $name) | .rect | "\(.x) \(.y) \(.width)"' | head -1; }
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

    log=$out/wayland-gallery.log
    "$gallery" >"$log" 2>&1 &
    pid=$!
    wait_for grep -q "first frame presented" "$log"
    # wtype is a virtual keyboard (zwp_virtual_keyboard_v1); sway focuses the new window.
    # Each run is a new keyboard with its own keymap, and the client never sees the first
    # press after sway switches to it (sway re-enters the surface with that key already
    # held), so every run starts with a throwaway Shift tap.
    wayland_keys() {
        # The pause lets sway finish switching to the new keyboard before the real keys:
        # without it a key is now and then lost to the re-entry.
        local args=(-k Shift_L -s 100)
        if [ "$1" = type ]; then
            wtype "${args[@]}" -d 30 "$2"
        else
            for key in "$@"; do
                case $key in
                    *+*) args+=(-M "${key%%+*}" "${key#*+}" -m "${key%%+*}") ;;
                    space) args+=(" ") ;;
                    *) args+=(-k "$key") ;;
                esac
            done
            wtype "${args[@]}"
        fi
        sleep 0.1
    }
    gallery_keys wayland_keys
    grim "$out/wayland-gallery.png"
    read -r wx wy _ <<<"$(rect 'Bevel Gallery')"
    wl_click() { pointer move $((wx + $1)) $((wy + $2)); pointer click; sleep 0.1; }
    wl_right() { pointer move $((wx + $1)) $((wy + $2)); pointer right-click; sleep 0.1; }
    wl_shot() { grim "$out/wayland-gallery-$1.png"; }
    gallery_themes wayland_keys wl_shot
    gallery_menus wl_click wl_right wayland_keys wl_shot
    stop_app

    log=$out/wayland-ide.log
    BEVEL_DOCK_PIN=1 "$ide" >"$log" 2>&1 &
    pid=$!
    wait_for grep -q "first frame presented" "$log"
    ide_rect() { swaymsg -t get_tree | jq -r '.. | objects | select(.name? // "" | startswith("Bevel Studio")) | .rect | "\(.x) \(.y)"' | head -1; }
    wait_for bash -c 'swaymsg -t get_tree | jq -e ".. | objects | select(.name? // \"\" | startswith(\"Bevel Studio\"))" >/dev/null'
    read -r wx wy <<<"$(ide_rect)"
    swaymsg '[title="^Bevel Studio"] focus' >/dev/null
    sleep 0.3
    pointer move $((wx + 600)) $((wy + 749))
    pointer click
    sleep 0.4
    pointer move $((wx + 118)) $((wy + 32))
    pointer click
    sleep 0.3
    # View → Float Active Pane, the row after Debug Windows (Classic menu rows are 17 px).
    pointer move $((wx + 160)) $((wy + 207))
    pointer click
    sleep 0.5
    wait_for bash -c 'swaymsg -t get_tree | jq -e ".. | objects | select(.name? == \"Object Inspector\")" >/dev/null'
    read -r fx fy _ <<<"$(rect 'Object Inspector')"
    grim "$out/wayland-ide-floating.png"
    echo "wayland: floating a dock pane opened a tool window"
    # The compositor will not report a cross-window drag; double-clicking the in-window
    # title bar is the docking path Wayland can guarantee (DESIGN.md §5.4).
    pointer move $((fx + 30)) $((fy + 8))
    pointer click
    sleep 0.1
    pointer click
    wait_for bash -c '! swaymsg -t get_tree | jq -e ".. | objects | select(.name? == \"Object Inspector\")" >/dev/null'
    echo "wayland: double-clicking the floating title bar re-docked the pane"
    dock_pin
    pointer move $((wx + pin_x)) $((wy + pin_y))
    pointer click
    wait_for grep -q "dock pane.*auto-hidden" "$log"
    sleep 0.4
    grim "$out/wayland-ide-autohide.png"
    pointer move $((wx + 20)) $((wy + 170))
    sleep 0.8
    grim "$out/wayland-ide-flyout.png"
    echo "wayland: the pin auto-hid the pane and its tab opened a flyout"
    stop_app

    log=$out/wayland-workbench.log
    "$workbench" >"$log" 2>&1 &
    pid=$!
    wait_for grep -q "first frame presented" "$log"
    wait_for bash -c 'swaymsg -t get_tree | jq -e ".. | objects | select(.name? // \"\" | startswith(\"Bevel Workbench\"))" >/dev/null'
    swaymsg '[title="^Bevel Workbench"] focus' >/dev/null
    sleep 0.3
    wayland_keys alt+b Return
    wait_for grep -q "Build succeeded" "$log"
    grim "$out/wayland-workbench.png"
    echo "wayland: the workbench built from its Build menu"
    stop_app

    log=$out/wayland-explorer.log
    "$explorer" >"$log" 2>&1 &
    pid=$!
    wait_for grep -q "first frame presented" "$log"
    explorer_rect() { swaymsg -t get_tree | jq -r '.. | objects | select(.name? // "" | startswith("Exploring")) | .rect | "\(.x) \(.y)"' | head -1; }
    wait_for test -n "$(explorer_rect)"
    read -r wx wy <<<"$(explorer_rect)"
    # Move the floating window to the top-left so the context menu, anchored at the window
    # point (400, 400), has room to open downwards; New Folder is then the window-relative
    # point (450, 522), below the 460 px window. sway's own placement could otherwise put
    # the window low enough for the menu to flip up. Wait until the compositor has applied
    # the move before reading the position: the click points are relative to it, and a
    # sleep left them above the window if the move landed later.
    swaymsg '[title="^Exploring"] move position 0 0' >/dev/null
    wait_for bash -c 'swaymsg -t get_tree | jq -e ".. | objects | select(.name? // \"\" | startswith(\"Exploring\")) | .rect | (.x == 0 and .y == 0)" >/dev/null'
    read -r wx wy <<<"$(explorer_rect)"
    wl_shot() { grim "$out/wayland-explorer-$1.png"; }
    menu_new_folder() { wl_click 450 522; }
    dialog_ready() {
        wait_for bash -c 'swaymsg -t get_tree | jq -e ".. | objects | select(.name? == \"$1\")" >/dev/null' _ "$1"
    }
    explorer_popups wl_click wl_right wayland_keys wl_shot
    stop_app

    log=$out/wayland-mapper.log
    "$mapper" >"$log" 2>&1 &
    pid=$!
    wait_for grep -q "first frame presented" "$log"
    mapper_rect() { swaymsg -t get_tree | jq -r '.. | objects | select(.name? // "" | startswith("Mapper")) | .rect | "\(.x) \(.y)"' | head -1; }
    wait_for test -n "$(mapper_rect)"
    read -r wx wy <<<"$(mapper_rect)"
    wl_drag() {
        local down=${5:-down} up=${6:-up}
        pointer move $((wx + $1)) $((wy + $2))
        pointer "$down"
        sleep 0.1
        for step in 1 2 3 4; do
            pointer move $((wx + $1 + ($3 - $1) * step / 4)) $((wy + $2 + ($4 - $2) * step / 4))
        done
        pointer "$up"
        sleep 0.1
    }
    wl_pan() { wl_drag "$@" right-down right-up; }
    wl_wheel() { pointer move $((wx + $1)) $((wy + $2)); pointer "${4:-}wheel" "$3"; sleep 0.1; }
    wl_shot() { grim "$out/wayland-mapper-$1.png"; }
    mapper_drive wl_click wl_drag wl_pan wl_wheel wayland_keys wl_shot
    swaymsg exit >/dev/null 2>&1 || true
}

case $which in
    x11) x11 ;;
    wayland) wayland ;;
    all) x11; wayland ;;
    *) echo "usage: $0 [x11|wayland|all]" >&2; exit 2 ;;
esac
echo "== passed ($which); screenshots and logs in target/linux-ui/"
