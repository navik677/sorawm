// New notifications in a corner of the screen.
import Quickshell
import Quickshell.Services.Notifications
import Quickshell.Wayland
import QtQuick

PanelWindow {
    id: window
    // The sidebar lists them already.
    readonly property bool covered: Panels.current === "sidebar"
    readonly property int count: Notifications.popups.length
    /// Stays until the last card has left.
    property bool present: false
    onCountChanged: if (count) { present = true; gone.stop(); } else gone.restart()
    Timer { id: gone; interval: Motion.leave + 50; onTriggered: window.present = false }

    visible: present && list.opacity > 0
    // The whole height: a window that changes its size with the cards would jerk.
    readonly property bool low: Look.notifications.startsWith("bottom")
    readonly property bool leftmost: Look.notifications.endsWith("left")
    anchors { top: true; bottom: true; right: !leftmost; left: leftmost }
    implicitWidth: 372
    mask: Region { item: window.covered ? nothing : area }
    exclusionMode: ExclusionMode.Normal
    exclusiveZone: 0
    color: "transparent"
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "sora-shell-notifications"
    /// The card that is being answered.
    property var answering: null
    WlrLayershell.keyboardFocus: answering ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None

    Item { id: nothing }
    Item { id: area; x: list.x; y: window.low ? list.y + list.height - height : list.y; width: list.width; height: window.count ? list.contentHeight : 0 }
    Cards {
        id: list
        // On a small screen the top panel reaches into the corner: go below it.
        x: window.leftmost ? 12 : 0
        fromLeft: window.leftmost
        verticalLayoutDirection: window.low ? ListView.BottomToTop : ListView.TopToBottom
        y: window.low ? 12 : Panels.top.width / 2 + window.width > (window.screen?.width ?? 1920) / 2 ? Panels.top.height + 12 : 12
        Behavior on y { NumberAnimation { duration: Motion.enter; easing.type: Easing.OutQuint } }
        width: 360
        height: parent.height - y - (window.low ? 12 : 0)
        interactive: false
        opacity: window.covered ? 0 : 1
        Behavior on opacity { NumberAnimation { duration: Motion.quick } }
        model: ScriptModel { values: Notifications.popups }
        delegate: NotificationCard {
            id: card
            required property Notification modelData
            notification: modelData
            width: ListView.view.width
            // A card on its way out does nothing any more.
            enabled: Notifications.popups.includes(modelData)
            readonly property bool writes: replying && enabled
            onWritesChanged: if (writes) window.answering = card; else if (window.answering === card) window.answering = null
            Component.onDestruction: if (window.answering === card) window.answering = null
            onDismissed: { Notifications.hide(modelData); modelData?.dismiss(); }

            HoverHandler { id: hover }
            Timer {
                // Critical ones stay until they are seen.
                running: card.enabled && !hover.hovered && !card.critical && !card.replying
                interval: card.modelData?.expireTimeout > 0 ? Math.max(2000, Math.min(20000, card.modelData.expireTimeout * 1000)) : 6000
                onTriggered: Notifications.hide(card.modelData)
            }
        }
    }
}
