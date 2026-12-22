#!/usr/bin/env bash
# Locks the session before the computer goes to sleep, whoever asked for it (the
# lid, the power key, `systemctl suspend`), and when logind asks for a lock
# (`loginctl lock-session`). sora starts this in a native session; it ends with
# sora.
#
#   sora-sleep-lock          wait for sleep, holding a delay inhibitor of logind
command -v gdbus >/dev/null && command -v systemd-inhibit >/dev/null || exit 0
cli=${SORA_CLI:-sora-cli}

if [ "${1:-}" != --wait ]; then
    # The subscription ends when sora does.
    "$cli" subscribe >/dev/null &
    session=$!
    trap 'kill "$session" 2>/dev/null; pkill -P $$ 2>/dev/null' EXIT
    while kill -0 "$session" 2>/dev/null; do
        systemd-inhibit --what=sleep --mode=delay --who=sora --why="Lock the screen first" "$0" --wait &
        # Whichever comes first.
        wait -n
        # logind refuses new inhibitors while it goes to sleep.
        sleep 1
    done
    exit 0
fi

# Sleep goes on as soon as this process ends.
exec {events}< <(exec gdbus monitor --system --dest org.freedesktop.login1)
monitor=$!
trap 'kill "$monitor" 2>/dev/null' EXIT
while read -r line <&"$events"; do
    case $line in
        *"PrepareForSleep (true"*) sleeping=1 ;;
        *"login1.Session.Lock ("*) sleeping= ;;
        *) continue ;;
    esac
    "$cli" lock >/dev/null
    [ -n "$sleeping" ] || continue
    # logind waits five seconds at most.
    for _ in {1..40}; do
        case $("$cli" lockstatus) in locked*) break ;; esac
        sleep 0.1
    done
    exit 0
done
