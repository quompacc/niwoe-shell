# NIWOE: no shell without a password when the start fails.
#
# Stage 1 sources this file before its other core services. When one of them
# fails (fsck, mount), it calls emergency_shell; runit-void's own opens a
# root shell for whoever sits there. This one opens a menu: sign in, restart,
# switch off or go on starting. It also wins over an emergency_shell in
# /etc/rc.conf, which is read earlier.
emergency_shell() {
    /usr/libexec/niwoe-emergency || :
}
