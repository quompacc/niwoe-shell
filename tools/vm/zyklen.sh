#!/bin/bash
# zyklen.sh: repeat every lock, idle and wake path in the test VM and check
# after each one that nothing broke.
#
# Runs on the host. Input goes into the VM through QEMU (virsh), checks run
# over ssh. Expects the VM from docs/STAND.md with NIWOE running; the screen
# size is read from niri (the VM runs at 1920x1080).
#
#   NIWOE_VM_PASS=... tools/vm/zyklen.sh [RUNDEN] [ZYKLUS...]
#
# NIWOE_VM_PASS  the VM user's password (digits and lower-case letters);
#                never write it into the repo.
# NIWOE_VM_SSH   ssh host of the VM (default niwoe-vm)
# NIWOE_VM_DOM   libvirt domain (default niwoe-void)
# RUNDEN         rounds over all cycles (default 10)
# ZYKLUS         only these cycles (default all, see CYCLES below)
#
# After every cycle, with the session expected unlocked:
#   - no lock process is left,
#   - niri really is unlocked (it runs a spawn, which it refuses when locked),
#   - every monitor is on (kernel DPMS state),
#   - the shell is the same process (no crash and restart in between),
#   - the bar is on screen (layer niwoe-panel) and niri draws a real picture,
#     not black (a niri screenshot; "monitor on, only the pointer" is what
#     this catches in niri's scene, the scanout itself only shows on real
#     hardware),
#   - the shell log has no panic, protocol error, crash restart or lost unlock.
# A failed check is reported, the VM is brought back (unlocked), and the run
# goes on; the exit code is the number of failures.

set -u
SSH_HOST=${NIWOE_VM_SSH:-niwoe-vm}
DOMAIN=${NIWOE_VM_DOM:-niwoe-void}
PASS=${NIWOE_VM_PASS:?NIWOE_VM_PASS fehlt (Passwort des VM-Nutzers)}
ROUNDS=${1:-10}
shift $(($# > 0 ? 1 : 0))
CYCLES=(sperren falsches_passwort monitor_aus leerlauf leerlauf_gesperrt
    hub_offen statusmenue_offen sperre_absturz shell_absturz_gesperrt
    sperre_mit_maus aus_mit_maus sperre_und_aus_mit_maus
    leerlauf_echt leerlauf_echt_mit_maus)
[ $# -gt 0 ] && CYCLES=("$@")

# --- VM access -------------------------------------------------------------

vm() { ssh "$SSH_HOST" ". ~/niwoe-env.sh; $1"; }
qmp() { virsh -c qemu:///session qemu-monitor-command "$DOMAIN" "$1" >/dev/null; }

key() {
    local k
    for k in "$@"; do
        qmp "{\"execute\":\"input-send-event\",\"arguments\":{\"events\":[{\"type\":\"key\",\"data\":{\"down\":true,\"key\":{\"type\":\"qcode\",\"data\":\"$k\"}}}]}}"
        sleep 0.06
        qmp "{\"execute\":\"input-send-event\",\"arguments\":{\"events\":[{\"type\":\"key\",\"data\":{\"down\":false,\"key\":{\"type\":\"qcode\",\"data\":\"$k\"}}}]}}"
        sleep 0.06
    done
}

# Screen size in logical pixels, from niri.
read -r W H < <(vm 'niri msg -j focused-output' | python3 -I -c 'import json, sys
l = json.load(sys.stdin)["logical"]; print(l["width"], l["height"])')
[ -n "${W:-}" ] || { echo "Bildschirmgröße nicht lesbar"; exit 2; }

# Absolute pointer position X Y in screen pixels.
point() { echo $(($1 * 32767 / (W - 1))) $(($2 * 32767 / (H - 1))); }

# Left click at X Y.
click() {
    local x y
    read -r x y < <(point "$1" "$2")
    qmp "{\"execute\":\"input-send-event\",\"arguments\":{\"events\":[{\"type\":\"abs\",\"data\":{\"axis\":\"x\",\"value\":$x}},{\"type\":\"abs\",\"data\":{\"axis\":\"y\",\"value\":$y}}]}}"
    sleep 0.15
    qmp '{"execute":"input-send-event","arguments":{"events":[{"type":"btn","data":{"down":true,"button":"left"}}]}}'
    sleep 0.08
    qmp '{"execute":"input-send-event","arguments":{"events":[{"type":"btn","data":{"down":false,"button":"left"}}]}}'
}

# Keep moving the mouse for SECONDS, as someone does who wants to stop the
# screen from locking or going dark. Run it in the background.
jiggle() {
    local end=$((SECONDS + $1)) i=0 x y
    while [ $SECONDS -lt $end ]; do
        read -r x y < <(point $((W / 3 + (i % 2) * W / 4)) $((H / 3 + (i % 3) * H / 8)))
        qmp "{\"execute\":\"input-send-event\",\"arguments\":{\"events\":[{\"type\":\"abs\",\"data\":{\"axis\":\"x\",\"value\":$x}},{\"type\":\"abs\",\"data\":{\"axis\":\"y\",\"value\":$y}}]}}"
        i=$((i + 1))
        sleep 0.04
    done
}

# Delay before the action under test, shifted every round so the mouse
# moves before, at and after the moment it takes effect.
race_delay() { echo "0.$(((ROUND * 17) % 10))"; }

type_text() {
    local i c
    for ((i = 0; i < ${#1}; i++)); do
        c=${1:i:1}
        [[ $c =~ [a-z0-9] ]] || { echo "Zeichen '$c' kann nicht getippt werden" >&2; exit 2; }
        key "$c"
    done
    key ret
}

# --- State -----------------------------------------------------------------

# The worker process: the child of the oldest process with that name (its guard).
worker() { vm "g=\$(pgrep -o -x $1) && pgrep -P \$g -x $1"; }
locked() { [ "$(vm 'rm -f /tmp/niwoe-zyklus; niri msg action spawn -- touch /tmp/niwoe-zyklus; sleep 0.4; [ -e /tmp/niwoe-zyklus ] && echo frei')" != frei ]; }
dpms() { vm 'cat /sys/class/drm/card*-*/dpms 2>/dev/null | sort -u | tr "\n" " "'; }
# niri's own picture of the screen is not black. Needs Python with Pillow on
# the host; a niri screenshot also leaves a notification behind.
SHOT=$(mktemp -d)
trap 'rm -rf "$SHOT"' EXIT
picture_ok() {
    vm 'rm -f ~/Pictures/Screenshots/niwoe-zyklus.png; niri msg action screenshot-screen --write-to-disk true --show-pointer false --path ~/Pictures/Screenshots/niwoe-zyklus.png >/dev/null; sleep 0.8' || return 1
    scp -q "$SSH_HOST:Pictures/Screenshots/niwoe-zyklus.png" "$SHOT/s.png" || return 1
    python3 -I -c 'import sys; from PIL import Image, ImageStat
im = Image.open(sys.argv[1]).convert("L")
bar = im.crop((0, 0, im.width, 64))
sys.exit(0 if ImageStat.Stat(im).mean[0] > 20 and ImageStat.Stat(bar).stddev[0] > 5 else 1)' "$SHOT/s.png"
}
log_lines() { vm 'wc -l < ~/shell.log'; }

wait_for() { # SECONDS COMMAND...: retry until the command succeeds
    local end=$((SECONDS + $1))
    shift
    until "$@"; do
        [ $SECONDS -ge $end ] && return 1
        sleep 0.3
    done
}
no_lock() { [ -z "$(vm 'pgrep -x niwoe-lock')" ]; }
lock_up() { [ -n "$(worker niwoe-lock)" ] && locked; }
monitors_on() { [ "$(dpms)" = "On " ]; }
monitors_off() { [[ "$(dpms)" != *On* ]]; }

lock_now() { vm 'niwoe-ctl lock' >/dev/null; wait_for 5 lock_up; }
unlock() { type_text "$PASS"; wait_for 8 no_lock; }

# --- Checks ----------------------------------------------------------------

FAILS=0
problems=()
fail() { problems+=("$1"); }

check_unlocked() { # EXPECT_SHELL_RESTART(0/1)
    wait_for 8 no_lock || fail "Sperrprozess läuft noch"
    locked && fail "niri ist noch gesperrt"
    monitors_on || fail "Monitor nicht an: $(dpms)"
    local now
    now=$(worker niwoe-shell)
    if [ -z "$now" ]; then
        fail "Shell läuft nicht"
    elif [ "$1" = 0 ] && [ "$now" != "$SHELL_PID" ]; then
        fail "Shell wurde neu gestartet ($SHELL_PID -> $now)"
    fi
    SHELL_PID=$now
    vm 'niri msg layers' | grep -q '"niwoe-panel"' || fail "Leiste fehlt"
    picture_ok || fail "kein Bild (schwarz oder ohne Leiste)"
    local pattern='panicked|Protocol error|unlock not confirmed'
    [ "$1" = 0 ] && pattern="$pattern|restarted after a crash"
    local found
    found=$(vm "tail -n +$((LOG_MARK + 1)) ~/shell.log | sed 's/\x1b\[[0-9;]*m//g' | grep -E '$pattern' | head -3")
    [ -n "$found" ] && fail "Log: $found"
}

recover() {
    if [ -n "$(vm 'pgrep -x niwoe-lock')" ] || locked; then
        [ -z "$(vm 'pgrep -x niwoe-lock')" ] && vm 'niwoe-ctl lock' >/dev/null && sleep 2
        unlock
    fi
    monitors_on || key shift
    key esc
    sleep 1
    SHELL_PID=$(worker niwoe-shell)
}

# --- Cycles ----------------------------------------------------------------
# Each cycle returns with the session unlocked; it may fail() on the way.

cycle_sperren() { lock_now || fail "Sperre kam nicht"; unlock; check_unlocked 0; }

cycle_falsches_passwort() {
    lock_now || fail "Sperre kam nicht"
    type_text wrong
    sleep 2.5
    lock_up || fail "falsches Passwort hat entsperrt"
    unlock
    check_unlocked 0
}

cycle_monitor_aus() {
    lock_now || fail "Sperre kam nicht"
    vm 'niri msg output Virtual-1 off'
    sleep 1.5
    vm 'niri msg output Virtual-1 on'
    sleep 2
    lock_up || fail "nach Monitor aus/an nicht mehr gesperrt"
    unlock
    check_unlocked 0
}

cycle_leerlauf() {
    vm 'niri msg action power-off-monitors'
    wait_for 5 monitors_off || fail "Monitor ging nicht aus"
    sleep 1
    key shift
    wait_for 5 monitors_on || fail "Taste weckte den Monitor nicht"
    check_unlocked 0
}

cycle_leerlauf_gesperrt() {
    lock_now || fail "Sperre kam nicht"
    vm 'niri msg action power-off-monitors'
    wait_for 5 monitors_off || fail "Monitor ging nicht aus"
    sleep 1
    key shift
    wait_for 5 monitors_on || fail "Taste weckte den Monitor nicht"
    lock_up || fail "nach dem Aufwachen nicht mehr gesperrt"
    unlock
    check_unlocked 0
}

cycle_hub_offen() {
    click 32 32
    sleep 0.8
    lock_now || fail "Sperre kam nicht"
    unlock
    check_unlocked 0
    key esc
}

cycle_statusmenue_offen() {
    click $((W - 120)) 32  # the status button, third from the right
    sleep 0.8
    lock_now || fail "Sperre kam nicht"
    unlock
    check_unlocked 0
    key esc
}

cycle_sperre_absturz() {
    lock_now || fail "Sperre kam nicht"
    local old new
    old=$(worker niwoe-lock)
    vm "kill -9 $old"
    sleep 2.5
    new=$(worker niwoe-lock)
    [ -n "$new" ] && [ "$new" != "$old" ] || fail "Wächter startete die Sperre nicht neu"
    locked || fail "nach Absturz der Sperre entsperrt"
    unlock
    check_unlocked 0
}

cycle_shell_absturz_gesperrt() {
    lock_now || fail "Sperre kam nicht"
    vm "kill -9 $SHELL_PID"
    sleep 3
    lock_up || fail "nach Absturz der Shell nicht mehr gesperrt"
    unlock
    check_unlocked 1
}

# The mouse moves while the lock comes up: the lock must still hold, the
# monitor must stay on.
cycle_sperre_mit_maus() {
    jiggle 3 &
    sleep "$(race_delay)"
    lock_now || fail "Sperre kam nicht"
    wait
    lock_up || fail "Mausbewegung hob die Sperre auf"
    monitors_on || fail "Monitor nicht an: $(dpms)"
    unlock
    check_unlocked 0
}

# The mouse moves while the monitors go off and keeps moving after: they
# must come back on.
cycle_aus_mit_maus() {
    jiggle 3 &
    sleep "$(race_delay)"
    vm 'niri msg action power-off-monitors'
    wait
    wait_for 5 monitors_on || fail "Monitor kam nicht zurück: $(dpms)"
    check_unlocked 0
}

# Lock and monitors off together, as the idle path does, with the mouse
# moving through it.
cycle_sperre_und_aus_mit_maus() {
    jiggle 3 &
    sleep "$(race_delay)"
    vm 'niwoe-ctl lock; niri msg action power-off-monitors'
    wait
    wait_for 5 monitors_on || fail "Monitor kam nicht zurück: $(dpms)"
    wait_for 5 lock_up || fail "Sperre kam nicht"
    unlock
    check_unlocked 0
}

# The real idle path: niri reports idle to swayidle, which turns the
# monitors off; input wakes them. A short test timeout stands in for the
# configured one.
idle_start() {
    vm "swayidle -w timeout $1 'niri msg action power-off-monitors' >/dev/null 2>&1 & echo \$! > /tmp/niwoe-zyklus-idle"
}
idle_stop() { vm 'kill $(cat /tmp/niwoe-zyklus-idle) 2>/dev/null; rm -f /tmp/niwoe-zyklus-idle'; }

cycle_leerlauf_echt() {
    idle_start 2
    wait_for 8 monitors_off || fail "Leerlauf schaltete den Monitor nicht aus"
    sleep 1
    key shift
    wait_for 5 monitors_on || fail "Taste weckte den Monitor nicht"
    idle_stop
    check_unlocked 0
}

# The mouse starts moving right around the idle timeout: the monitors may
# go off or not, but they must be on when the moving goes on.
cycle_leerlauf_echt_mit_maus() {
    idle_start 2
    sleep "1.$(((ROUND * 37) % 10))"
    jiggle 3
    wait_for 5 monitors_on || fail "Monitor kam nicht zurück: $(dpms)"
    idle_stop
    check_unlocked 0
}

# --- Run -------------------------------------------------------------------

SHELL_PID=$(worker niwoe-shell)
[ -n "$SHELL_PID" ] || { echo "Shell läuft nicht in der VM"; exit 2; }
locked && { echo "VM ist gesperrt; erst entsperren"; exit 2; }
vm 'niri msg action power-on-monitors' 2>/dev/null
key esc
echo "$ROUNDS Runden: ${CYCLES[*]}"
start=$SECONDS
for ((ROUND = 1; ROUND <= ROUNDS; ROUND++)); do
    for c in "${CYCLES[@]}"; do
        LOG_MARK=$(log_lines)
        problems=()
        t=$SECONDS
        "cycle_$c"
        if [ ${#problems[@]} -eq 0 ]; then
            printf 'Runde %d  %-24s ok (%ds)\n' "$ROUND" "$c" $((SECONDS - t))
        else
            FAILS=$((FAILS + 1))
            printf 'Runde %d  %-24s FEHLER\n' "$ROUND" "$c"
            printf '    - %s\n' "${problems[@]}"
            recover
        fi
    done
done
echo "Fertig nach $((SECONDS - start)) s: $((ROUNDS * ${#CYCLES[@]})) Zyklen, $FAILS mit Fehler"
exit $FAILS
