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
    # runit reboots when the owner may execute /etc/runit/reboot (a link
    # into /run). /run is mounted noexec, so `[ -x ]` (access(2)) is always
    # false there and every reboot showed "Wird ausgeschaltet"; read the
    # mode bits instead, as runit does.
    case $(stat -L -c %a /etc/runit/reboot 2>/dev/null) in
    [1357]??) plymouthd --mode=reboot --attach-to-session ;;
    *) plymouthd --mode=shutdown --attach-to-session ;;
    esac
    plymouth show-splash
fi
