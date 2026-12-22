// A panel that slides in from an edge of the screen, above the bar.
import Quickshell
import Quickshell.Wayland
import QtQuick

PanelWindow {
    id: drawer
    required property string name
    /// "left", "right" (full height) or "bottom" (centered).
    property string edge: "bottom"
    property real panelWidth: 380
    property real panelHeight: 300
    default property alias content: holder.data

    readonly property int gap: 8
    readonly property bool open: Panels.current === name
    readonly property bool pinned: open && Panels.pinned
    readonly property bool side: edge !== "bottom"
    property real shown: open ? 1 : 0

    anchors { top: true; bottom: true; left: true; right: true }
    exclusionMode: ExclusionMode.Normal
    exclusiveZone: 0
    color: "transparent"
    visible: open || shown > 0
    // Unless it was opened on purpose, the rest of the screen stays usable.
    mask: Region { item: drawer.pinned ? everything : drawer.open ? zone : nothing }
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "sora-shell-" + name
    WlrLayershell.keyboardFocus: pinned ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None

    Behavior on shown {
        NumberAnimation {
            duration: drawer.open ? 380 : 220
            easing.type: Easing.BezierSpline
            easing.bezierCurve: drawer.open ? [0.05, 0.7, 0.1, 1, 1, 1] : [0.3, 0, 0.8, 0.15, 1, 1]
        }
    }

    Item { id: nothing }
    Item {
        id: everything
        anchors.fill: parent
        focus: true
        Keys.onEscapePressed: Panels.close()
        MouseArea { anchors.fill: parent; onClicked: Panels.close() }

        // Where the pointer may be without closing the panel: up to the edge.
        Item {
            id: zone
            x: drawer.edge === "right" ? parent.width - width : 0
            width: drawer.side ? drawer.panelWidth + drawer.gap * 2 : parent.width
            height: parent.height
            HoverHandler { id: hover }
        }
        Rectangle {
            id: panel
            width: Math.min(drawer.panelWidth, parent.width - drawer.gap * 2)
            height: drawer.side ? parent.height - drawer.gap * 2 : Math.min(drawer.panelHeight, parent.height - drawer.gap * 2)
            x: {
                const hidden = 1 - drawer.shown;
                if (drawer.edge === "left") return drawer.gap - (width + drawer.gap * 2) * hidden;
                if (drawer.edge === "right") return parent.width - width - drawer.gap + (width + drawer.gap * 2) * hidden;
                return Math.round((parent.width - width) / 2);
            }
            y: drawer.side ? drawer.gap : parent.height - (height + drawer.gap) * drawer.shown
            radius: Theme.radius
            color: Theme.panel
            border { width: Theme.border; color: Theme.accent }
            Behavior on height { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }

            MouseArea { anchors.fill: parent }
            Item {
                id: holder
                anchors { fill: parent; margins: 14 }
                clip: true
            }
        }
    }
    Timer {
        interval: 400
        running: drawer.open && !drawer.pinned && !hover.hovered
        onTriggered: Panels.close()
    }
}
