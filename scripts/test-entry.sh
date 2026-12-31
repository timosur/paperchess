#!/bin/sh
# Test of backend/entry (the wrapper) with the real backend built for this machine: a shell fake
# cannot set PR_SET_PDEATHSIG, and the exit paths are the backend's. Every case ends with the
# role file at `gadget` and no process left. Usage: scripts/test-entry.sh
set -u
cd "$(dirname "$0")/.." || exit 2
root=$(pwd)

(cd backend && cargo build -q) || { echo "FAIL: the backend does not build"; exit 1; }
binary=$root/backend/target/debug/paperchess
[ -x "$binary" ] || binary=$(cd backend && cargo metadata --format-version 1 --no-deps | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')/debug/paperchess
[ -x "$binary" ] || { echo "FAIL: no backend binary"; exit 1; }

tmp=$(mktemp -d "${TMPDIR:-/tmp}/paperchess-entry.XXXXXX") || exit 2
mkdir -p "$tmp/pkg/backend"
cp backend/entry "$tmp/pkg/backend/entry"
cp "$binary" "$tmp/pkg/backend/paperchess"
chmod +x "$tmp/pkg/backend/entry"

failures=0
pids=""
cleanup() {
    for p in $pids; do kill -9 "$p" 2>/dev/null; done
    rm -rf "$tmp"
}
trap cleanup EXIT

fail() { echo "FAIL: $*"; failures=$((failures + 1)); }
pass() { echo "ok:   $*"; }

# Gone: not there, or only a zombie nobody has collected.
gone() {
    [ -r "/proc/$1/stat" ] || return 0
    state=$(sed 's/^.*) //' "/proc/$1/stat" | cut -c1)
    [ "$state" = Z ]
}

wait_gone() { # pid
    n=0
    while ! gone "$1"; do
        n=$((n + 1)); [ $n -gt 200 ] && return 1
        sleep 0.05
    done
}

wait_for_file() {
    n=0
    while [ ! -s "$1" ]; do
        n=$((n + 1)); [ $n -gt 200 ] && return 1
        sleep 0.05
    done
}

wait_role() { # want
    n=0
    while [ "$(cat "$role" 2>/dev/null)" != "$1" ]; do
        n=$((n + 1)); [ $n -gt 200 ] && return 1
        sleep 0.05
    done
}

# Start the wrapper with a listener that plays AppLoad. Sets: role, wrapper, backend, listener.
start() { # case-name [VAR=value]
    case=$tmp/$1
    mkdir -p "$case"
    role=$case/role
    [ -n "${norole:-}" ] || printf host > "$role"
    perl "$root/scripts/seqpacket-listen.pl" "$case/sock" "$case/backend.pid" &
    listener=$!
    pids="$pids $listener"
    n=0; while [ ! -S "$case/sock" ]; do n=$((n + 1)); [ $n -gt 100 ] && break; sleep 0.05; done
    env PAPERCHESS_USB_ROLE="$role" PAPERCHESS_DATA_DIR="$case/data" \
        PAPERCHESS_ENGINE=/nonexistent PAPERCHESS_USB_SYSFS="$case/sys" PAPERCHESS_USB_DEVFS="$case/dev" \
        ${2:+"$2"} "$tmp/pkg/backend/entry" "$case/sock" > "$case/out" 2>&1 &
    wrapper=$!
    pids="$pids $wrapper"
    if wait_for_file "$case/backend.pid"; then
        backend=$(cat "$case/backend.pid")
        pids="$pids $backend"
    else
        backend=""
    fi
}

# 1. A backend that panics: the wrapper's exit path runs and the port is back in gadget.
case_panic() {
    case=$tmp/panic; mkdir -p "$case"; role=$case/role; printf host > "$role"
    env PAPERCHESS_USB_ROLE="$role" PAPERCHESS_DATA_DIR="$case/data" PAPERCHESS_TEST_PANIC=1 \
        "$tmp/pkg/backend/entry" "$case/no-socket" > "$case/out" 2>&1
    status=$?
    [ "$(cat "$role")" = gadget ] || { fail "panic: the role is $(cat "$role")"; return; }
    [ "$status" -ne 0 ] || { fail "panic: the wrapper says success"; return; }
    grep -q "PAPERCHESS_TEST_PANIC" "$case/out" || { fail "panic: the backend did not panic"; return; }
    pass "a backend that panics ends with gadget (status $status)"
}

# 2. A backend killed with SIGKILL cannot write anything: the wrapper does.
case_backend_killed() {
    start killed
    [ -n "$backend" ] || { fail "killed: the backend did not connect"; return; }
    printf host > "$role"   # the user connected the board
    kill -9 "$backend"
    wait "$wrapper"; status=$?
    wait_role gadget || { fail "killed: the role is $(cat "$role")"; return; }
    wait_gone "$backend" || { fail "killed: the backend is still there"; return; }
    [ "$status" -ne 0 ] || { fail "killed: the wrapper says success"; return; }
    kill "$listener" 2>/dev/null
    pass "a backend killed with SIGKILL ends with gadget, written by the wrapper (status $status)"
}

# 3. The wrapper killed with SIGKILL: the kernel sends SIGTERM to the backend (PDEATHSIG), whose
#    exit path writes gadget and ends.
case_wrapper_killed() {
    start wrapperkilled
    [ -n "$backend" ] || { fail "wrapper killed: the backend did not connect"; return; }
    printf host > "$role"
    kill -9 "$wrapper"
    wait "$wrapper" 2>/dev/null
    wait_role gadget || { fail "wrapper killed: the role is $(cat "$role")"; return; }
    wait_gone "$backend" || { fail "wrapper killed: the backend is an orphan"; return; }
    kill "$listener" 2>/dev/null
    pass "a wrapper killed with SIGKILL: the backend got SIGTERM, wrote gadget and is gone"
}

# 4. SIGTERM to the wrapper is passed on: the backend leaves by its own exit path.
case_wrapper_term() {
    start term
    [ -n "$backend" ] || { fail "term: the backend did not connect"; return; }
    printf host > "$role"
    kill -TERM "$wrapper"
    wait "$wrapper"; status=$?
    wait_role gadget || { fail "term: the role is $(cat "$role")"; return; }
    wait_gone "$backend" || { fail "term: the backend is still there"; return; }
    [ "$status" -eq 0 ] || { fail "term: the wrapper ended with $status"; return; }
    kill "$listener" 2>/dev/null
    pass "SIGTERM to the wrapper reaches the backend: gadget, no orphan, status 0"
}

# 5. The socket closes (AppLoad closed the app): the backend ends and so does the wrapper.
case_socket_closed() {
    start closed
    [ -n "$backend" ] || { fail "closed: the backend did not connect"; return; }
    printf host > "$role"
    kill -9 "$listener"
    wait "$wrapper"; status=$?
    wait_role gadget || { fail "closed: the role is $(cat "$role")"; return; }
    [ "$status" -eq 0 ] || { fail "closed: the wrapper ended with $status"; return; }
    pass "a closed socket ends the backend and the wrapper with gadget"
}

# 6. The role file is written at start: whatever a crash left is undone.
case_start() {
    start start
    [ -n "$backend" ] || { fail "start: the backend did not connect"; return; }
    # The backend writes gadget again after it connects (truncate, then write): wait for it.
    wait_role gadget || { fail "start: the role is $(cat "$role")"; return; }
    kill -TERM "$wrapper"; wait "$wrapper"
    kill "$listener" 2>/dev/null
    pass "the port is gadget at start"
}

# 7. SIGTERM straight after the start, possibly before the backend exists. The window is a few
#    milliseconds wide and cannot be hit on cue (a shell has no hook between the trap and the
#    child), so this runs the race many times: every run must end at gadget, with the wrapper
#    gone and no backend left, whichever side of the window the signal fell. It never fails for
#    timing, only for a wrong result. It is best-effort: it cannot reliably hit the window, and a
#    green run does not prove there is no gap. The guarantee comes from the order in backend/entry
#    (the trap is installed before the backend starts, and checked again after), which the code
#    review checks.
case_early_term() {
    case=$tmp/early; mkdir -p "$case"; role=$case/role
    i=0
    while [ $i -lt 25 ]; do
        i=$((i + 1))
        printf host > "$role"
        sock=$case/s$i.sock
        env PAPERCHESS_USB_ROLE="$role" PAPERCHESS_DATA_DIR="$case/data" "$tmp/pkg/backend/entry" "$sock" > "$case/out" 2>&1 &
        w=$!
        pids="$pids $w"
        # The trap is installed before the first gadget write: once the role reads gadget, a signal
        # no longer kills the wrapper before it can answer. (A signal before that is covered by the
        # backend's own start-time restore.)
        n=0; while [ "$(cat "$role")" != gadget ] && [ $n -lt 400 ]; do n=$((n + 1)); sleep 0.005; done
        kill -TERM "$w" 2>/dev/null
        wait "$w"
        [ "$(cat "$role")" = gadget ] || { fail "early term (run $i): the role is $(cat "$role")"; return; }
        for c in /proc/[0-9]*/cmdline; do
            if tr '\0' ' ' < "$c" 2>/dev/null | grep -q "$sock"; then
                p=${c#/proc/}; p=${p%/cmdline}
                wait_gone "$p" || { fail "early term (run $i): a process with $sock is left (pid $p)"; return; }
            fi
        done
    done
    pass "SIGTERM right after the start (25 runs) always ends at gadget with no process left"
}

# 8. No role file (a tablet that is not a reMarkable 2): a panic, SIGKILL of the backend and SIGTERM
#    end without a file created and without a word about the USB port.
no_role_left() { # case-name
    [ ! -e "$role" ] || { fail "$1: the role file was created"; return 1; }
    ! grep -q "gadget\|USB" "$tmp/$1/out" || { fail "$1: the output mentions the USB port"; return 1; }
}

case_no_role_file() {
    case=$tmp/norole-panic; mkdir -p "$case"; role=$case/role
    env PAPERCHESS_USB_ROLE="$role" PAPERCHESS_DATA_DIR="$case/data" PAPERCHESS_TEST_PANIC=1 \
        "$tmp/pkg/backend/entry" "$case/no-socket" > "$case/out" 2>&1
    no_role_left norole-panic || return

    norole=1
    start norole-killed
    [ -n "$backend" ] || { fail "no role, killed: the backend did not connect"; norole=; return; }
    kill -9 "$backend"; wait "$wrapper"
    kill "$listener" 2>/dev/null
    no_role_left norole-killed || { norole=; return; }

    start norole-term
    [ -n "$backend" ] || { fail "no role, term: the backend did not connect"; norole=; return; }
    kill -TERM "$wrapper"; wait "$wrapper"
    wait_gone "$backend" || fail "no role, term: the backend is still there"
    kill "$listener" 2>/dev/null
    norole=
    no_role_left norole-term || return
    pass "without the role file a panic, a kill and SIGTERM create no file and say nothing about the USB port"
}

case_panic
case_no_role_file
case_backend_killed
case_early_term
case_wrapper_killed
case_wrapper_term
case_socket_closed
case_start

if command -v shellcheck >/dev/null 2>&1; then
    shellcheck -s sh backend/entry && pass "shellcheck backend/entry" || fail "shellcheck backend/entry"
else
    echo "note: shellcheck is not installed; backend/entry was only checked with sh -n and dash -n"
fi
sh -n backend/entry || fail "sh -n"
if command -v dash >/dev/null 2>&1; then dash -n backend/entry || fail "dash -n"; fi

if [ "$failures" -ne 0 ]; then
    echo "$failures failure(s)"
    exit 1
fi
echo "all wrapper tests passed"
