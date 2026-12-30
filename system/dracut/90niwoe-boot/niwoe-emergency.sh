#!/bin/sh
# Sourced by dracut's emergency_shell. After it dracut switches off.
# With a shell asked for on the command line there is nothing to do here;
# GRUB lets nobody change that line (01_niwoe_lock).
# A shutdown that fails calls it as well: nothing to say then.
if [ "${action-}" != Shutdown ] && ! getargbool 1 rd.shell && ! getarg rd.break >/dev/null; then
    plymouth quit 2>/dev/null
    stty sane </dev/console 2>/dev/null
    if [ -e /etc/niwoe-emergency-de ]; then
        printf '\n\n%s\n%s\n\n%s' \
            "NIWOE konnte die Systemplatte nicht öffnen." \
            "Bleibt es dabei: vom NIWOE-Stick starten und von dort reparieren." \
            "Eingabetaste: neu starten. a und Eingabetaste: ausschalten. " >/dev/console
    else
        printf '\n\n%s\n%s\n\n%s' \
            "NIWOE could not open the system disk." \
            "If this stays: start from the NIWOE stick and repair from there." \
            "Enter: restart. o and Enter: switch off. " >/dev/console
    fi
    if read -r niwoe_answer </dev/console; then
        case $niwoe_answer in
        a | A | o | O) poweroff -f ;;
        *) reboot -f ;;
        esac
    fi
fi
