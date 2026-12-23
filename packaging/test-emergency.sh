#!/bin/sh
# packaging/test-emergency.sh: the menu for a failed start, on a terminal of
# its own, with stand-ins for login, restart and switching off.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/bin"
for name in login reboot poweroff mount sync plymouth; do
    printf '#!/bin/sh\necho "%s $*" >>"%s/calls"\n' "$name" "$tmp" >"$tmp/bin/$name"
done
# As the real ones: nothing comes after them.
for name in reboot poweroff; do echo "kill \$PPID" >>"$tmp/bin/$name"; done
printf '#!/bin/sh\nshift 2\nexec "$@"\n' >"$tmp/bin/setsid"
chmod +x "$tmp"/bin/*
export PATH="$tmp/bin:$PATH" NIWOE_LOCALE_CONF="$tmp/locale.conf"
cat >"$tmp/bin/findmnt" <<'F'
#!/bin/sh
printf '/\n   [ ] target exists\n/mnt/x\n   [E] unreachable: UUID=1\n\n1 error\n'
F
chmod +x "$tmp/bin/findmnt"
# run ANSWERS: what was called; the menu itself lands in $tmp/screen.
run() {
    : >"$tmp/calls"
    printf "$1" | python3 -c '
import os, pty, sys, time
answers = sys.stdin.buffer.read()
pid, fd = pty.fork()
if pid == 0:
    os.environ["NIWOE_EMERGENCY_TTY"] = "/dev/tty"
    os.execvp("sh", ["sh", sys.argv[1]])
out = b""
try:
    while b"4  " not in out: out += os.read(fd, 4096) # first the menu, then keys
    os.write(fd, answers)
    while True:
        part = os.read(fd, 4096)
        if not part: break
        out += part
except OSError: pass
os.waitpid(pid, 0)
sys.stdout.buffer.write(out)' "$root/system/runit/niwoe-emergency" >"$tmp/screen"
    grep -v "^plymouth\|^sync" "$tmp/calls" | tr '\n' ';' || :
}
expect() { [ "$2" = "$3" ] && echo "PASS $1" || { echo "FAIL $1: $2, not $3"; exit 1; }; }
echo 'LANG=en_US.UTF-8' >"$tmp/locale.conf"
expect "4 goes on starting" "$(run '4\n')" ""
expect "anything else asks again" "$(run '\nsh\n/bin/sh\n4\n')" ""
expect "1 is login, and the menu comes back" "$(run '1\n1\n4\n')" "login ;login ;"
expect "2 restarts" "$(run '2\n')" "mount -o remount,ro /;reboot -f;"
expect "3 switches off" "$(run '3\n')" "mount -o remount,ro /;poweroff -f;"
expect "Ctrl+C does not end it" "$(run '\0031\n4\n')" "login ;"
run '4\n' >/dev/null
expect "English" "$(grep -c 'Sign in and repair' "$tmp/screen")" 1
expect "names the missing disk" "$(grep -c '/etc/fstab, /mnt/x: unreachable: UUID=1' "$tmp/screen")" 1
echo 'LANG="de_DE.UTF-8"' >"$tmp/locale.conf"; run '4\n' >/dev/null
expect "German" "$(grep -c 'Anmelden und reparieren' "$tmp/screen")" 1
