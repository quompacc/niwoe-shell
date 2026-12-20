# NIWOE: the splash for shutdown and reboot (runit stage 3).
# Installed as /etc/runit/shutdown.d/05-niwoe-splash.sh; /etc/runit/3
# sources it before 10-sv-stop.sh, so this is shell code, not a program.
#
# The session holds the screen, so the login service (and with it the
# session) stops first. VT 1 is cleared before (while niri still hides it)
# and after (the dying greeter may print an error), so the moment between
# the end of niri and the splash shows an empty console in the base colour
# (kernel palette, see system/grub/niwoe.cfg) and no old text. The splash
# then covers the messages of the following scripts.
if [ -z "$IS_CONTAINER" ] && command -v plymouthd >/dev/null; then
    printf '\033[2J\033[H' >/dev/tty1 2>/dev/null
    sv force-stop niwoe-greetd >/dev/null 2>&1
    printf '\033[2J\033[H' >/dev/tty1 2>/dev/null
    if [ -x /etc/runit/reboot ]; then
        plymouthd --mode=reboot --attach-to-session
    else
        plymouthd --mode=shutdown --attach-to-session
    fi
    plymouth show-splash
fi
