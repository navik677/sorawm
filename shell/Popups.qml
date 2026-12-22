// New notifications in the top right corner.
import Quickshell
import Quickshell.Services.Notifications
import Quickshell.Wayland
import QtQuick

PanelWindow {
    id: window
    // The sidebar lists them already.
    visible: Notifications.popups.length > 0 && Panels.current !== "sidebar"
    anchors { top: true; right: true }
    margins { top: 12; right: 12 }
    implicitWidth: 360
    implicitHeight: Math.max(1, column.implicitHeight)
    exclusionMode: ExclusionMode.Normal
    exclusiveZone: 0
    color: "transparent"
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "sora-shell-notifications"
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.None

    Column {
        id: column
        width: parent.width
        spacing: 8
        Repeater {
            model: ScriptModel { values: Notifications.popups }
            NotificationCard {
                id: card
                required property Notification modelData
                notification: modelData
                width: column.width
                onDismissed: { Notifications.hide(modelData); modelData?.dismiss(); }

                NumberAnimation on opacity { from: 0; to: 1; duration: 160 }
                HoverHandler { id: hover }
                Timer {
                    // Critical ones stay until they are seen.
                    running: !hover.hovered && !card.critical
                    interval: card.modelData?.expireTimeout > 0 ? Math.max(2000, Math.min(20000, card.modelData.expireTimeout * 1000)) : 6000
                    onTriggered: Notifications.hide(card.modelData)
                }
            }
        }
    }
}
