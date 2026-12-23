// The notification daemon: what pops up and what is kept for the sidebar.
pragma Singleton
import Quickshell
import Quickshell.Io
import Quickshell.Services.Notifications
import QtQuick

Singleton {
    id: notifications

    property bool silent: false
    /// Everything not dismissed yet, newest first: `Notification`s, then plain objects
    /// (`past`) for those of an earlier run.
    readonly property var all: server.trackedNotifications.values.slice().reverse().concat(past)
    property var past: []
    /// When the live ones came, by id.
    property var times: ({})
    /// Programs, the one with the newest message first: { app, entries }
    readonly property var groups: {
        const found = new Map();
        for (const entry of all) {
            const app = entry.appName || "";
            if (found.has(app)) found.get(app).entries.push(entry);
            else found.set(app, { app: app, entries: [entry] });
        }
        return [...found.values()];
    }

    function time(entry) { return entry?.past ? entry.time : times[entry?.id] ?? Date.now(); }
    /// "now", "12 min", "14:02", "Mon 14:02"
    function ago(entry, now) {
        const then = time(entry), minutes = Math.floor((now - then) / 60000);
        if (minutes < 1) return "now";
        if (minutes < 60) return minutes + " min";
        const date = new Date(then), today = new Date(now).toDateString() === date.toDateString();
        return Qt.formatDateTime(date, today ? "hh:mm" : "ddd hh:mm");
    }
    function dismiss(entry) {
        if (entry?.past) past = past.filter(other => other !== entry);
        else entry?.dismiss();
    }
    /// Shown as popups right now, newest first.
    property var popups: []

    function hide(notification) {
        popups = popups.filter(other => other !== notification);
        if (notification?.transient) notification.expire();
    }
    function clear() {
        popups = [];
        past = [];
        for (const notification of server.trackedNotifications.values.slice()) notification.dismiss();
    }

    NotificationServer {
        id: server
        keepOnReload: true
        actionsSupported: true
        inlineReplySupported: true
        imageSupported: true
        persistenceSupported: true
        // Text comes from anywhere, web pages included: no markup, no links.
        bodyMarkupSupported: false
        onNotification: notification => {
            notification.tracked = true;
            // After a reload it is in the file, too.
            const known = notification.lastGeneration ? notifications.past.find(entry => entry.id === notification.id && entry.summary === notification.summary) : undefined;
            notifications.times[notification.id] = known?.time ?? Date.now();
            if (known) notifications.past = notifications.past.filter(entry => entry !== known);
            // After a reload the old ones come again.
            if (notification.lastGeneration) return;
            const popups = () => notifications.popups;
            notification.closed.connect(() => notifications.popups = popups().filter(other => other !== notification));
            if (!notifications.silent || notification.urgency === NotificationUrgency.Critical)
                notifications.popups = [notification].concat(popups().filter(other => other !== notification)).slice(0, 5);
            else if (notification.transient) notification.expire();
        }
    }

    // ---- Kept over a restart, readable only for the user
    readonly property bool keeps: Theme.settings["shell.notification_history"] !== "false"
    readonly property string file: (Quickshell.env("XDG_STATE_HOME") || Quickshell.env("HOME") + "/.local/state") + "/sora/notifications.json"
    property bool loaded: false
    onAllChanged: if (loaded) save.restart()
    onKeepsChanged: if (loaded) save.restart()
    Timer {
        id: save
        interval: 1000
        onTriggered: {
            const week = Date.now() - 7 * 86400000;
            const list = !notifications.keeps ? [] : notifications.all.filter(entry => !entry.transient && notifications.time(entry) > week).slice(0, 100)
                .map(entry => ({ id: entry.id, time: notifications.time(entry), appName: entry.appName, summary: entry.summary, body: entry.body, appIcon: entry.appIcon }));
            store.setText(JSON.stringify(list));
        }
    }
    Process {
        running: true
        command: ["sh", "-c", 'umask 077; mkdir -p "${1%/*}" && { [ -e "$1" ] || echo "[]" >"$1"; } && chmod 600 "$1"', "sh", notifications.file]
        onExited: store.path = notifications.file
    }
    FileView {
        id: store
        atomicWrites: false
        printErrors: false
        onLoaded: {
            if (notifications.loaded) return;
            try {
                const live = server.trackedNotifications.values;
                const old = JSON.parse(text());
                for (const entry of old) {
                    const same = live.find(other => other.id === entry.id && other.summary === entry.summary);
                    if (same) notifications.times[same.id] = entry.time;
                }
                notifications.past = old.filter(entry => !live.some(other => other.id === entry.id && other.summary === entry.summary))
                    .map(entry => Object.assign(entry, { past: true, actions: [] }));
            } catch (error) {
                console.warn("notifications:", error);
            }
            notifications.loaded = true;
        }
    }
}
