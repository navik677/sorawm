// The notification daemon: what pops up and what is kept for the sidebar.
pragma Singleton
import Quickshell
import Quickshell.Services.Notifications
import QtQuick

Singleton {
    id: notifications

    property bool silent: false
    /// Everything not dismissed yet, newest first.
    readonly property var all: server.trackedNotifications.values.slice().reverse()
    /// Shown as popups right now, newest first.
    property var popups: []

    function hide(notification) {
        popups = popups.filter(other => other !== notification);
        if (notification?.transient) notification.expire();
    }
    function clear() {
        popups = [];
        for (const notification of all) notification.dismiss();
    }

    NotificationServer {
        id: server
        keepOnReload: true
        actionsSupported: true
        imageSupported: true
        persistenceSupported: true
        // Text comes from anywhere, web pages included: no markup, no links.
        bodyMarkupSupported: false
        onNotification: notification => {
            notification.tracked = true;
            // After a reload the old ones come again.
            if (notification.lastGeneration) return;
            const popups = () => notifications.popups;
            notification.closed.connect(() => notifications.popups = popups().filter(other => other !== notification));
            if (!notifications.silent || notification.urgency === NotificationUrgency.Critical)
                notifications.popups = [notification].concat(popups().filter(other => other !== notification)).slice(0, 5);
            else if (notification.transient) notification.expire();
        }
    }
}
