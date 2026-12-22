// A panel that slides in from an edge of the screen, above the bar.
import Quickshell
import Quickshell.Wayland
import QtQuick

PanelWindow {
    id: drawer
    required property string name
    /// "left", "right" (at the side), "top", "bottom" (centered) or "center".
    property string edge: "bottom"
    property real panelWidth: 380
    /// 0: from top to bottom.
    property real panelHeight: 0
    default property alias content: holder.data

    readonly property int gap: 8
    readonly property bool open: Panels.current === name
    readonly property bool pinned: open && Panels.pinned
    readonly property bool side: edge === "left" || edge === "right"
    /// 0 hidden, 1 in place.
    readonly property real shown: slide.value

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

    Spring { id: slide; target: drawer.open ? 1 : 0; settle: drawer.open ? Motion.enter : Motion.leave }
    // The size of a hidden panel changes at once.
    Spring { id: size; target: drawer.panelHeight; settle: Motion.leave; precision: 0.3; still: drawer.shown === 0 }

    Item { id: nothing }
    Item {
        id: everything
        anchors.fill: parent
        focus: true
        Keys.onEscapePressed: Panels.close()
        MouseArea { anchors.fill: parent; onClicked: Panels.close() }
        // Here and not in `zone`: buttons take the hover from everything that is
        // not their parent. The mask lets the pointer in only over the zone.
        HoverHandler { id: hover }

        // Where the pointer may be without closing the panel: up to the edge.
        Item {
            id: zone
            x: drawer.edge === "left" ? 0 : drawer.edge === "right" ? parent.width - width : (parent.width - width) / 2
            y: drawer.edge === "bottom" ? parent.height - height : drawer.edge === "center" ? (parent.height - height) / 2 : 0
            width: Math.min(parent.width, drawer.panelWidth + drawer.gap * 2)
            height: drawer.side ? parent.height : panel.height + drawer.gap * 2
        }
        Rectangle {
            id: panel
            width: Math.min(drawer.panelWidth, parent.width - drawer.gap * 2)
            height: drawer.panelHeight ? Math.min(size.value, parent.height - drawer.gap * 2) : parent.height - drawer.gap * 2
            x: {
                const hidden = 1 - drawer.shown;
                if (drawer.edge === "left") return drawer.gap - (width + drawer.gap * 2) * hidden;
                if (drawer.edge === "right") return parent.width - width - drawer.gap + (width + drawer.gap * 2) * hidden;
                return Math.round((parent.width - width) / 2);
            }
            y: {
                if (drawer.side) return Math.round((parent.height - height) / 2);
                if (drawer.edge === "top") return drawer.gap - (height + drawer.gap * 2) * (1 - drawer.shown);
                if (drawer.edge === "center") return Math.round((parent.height - height) / 2 + 40 * (1 - drawer.shown));
                return parent.height - (height + drawer.gap) * drawer.shown;
            }
            opacity: drawer.edge === "center" ? Math.min(1, drawer.shown) : 1
            radius: Theme.radius
            color: Theme.panel
            border { width: Theme.border; color: Theme.accent }

            MouseArea { anchors.fill: parent }
            Item {
                id: holder
                anchors { fill: parent; margins: 14 }
                clip: true
                // The content comes a little later than the frame.
                readonly property real late: 1 - Math.max(0, Math.min(1, (drawer.shown - 0.3) / 0.65))
                opacity: 1 - late
                transform: Translate {
                    x: drawer.edge === "left" ? -24 * holder.late : drawer.edge === "right" ? 24 * holder.late : 0
                    y: drawer.edge === "top" ? -24 * holder.late : drawer.edge === "bottom" ? 24 * holder.late : 0
                }
            }
        }
    }
    Timer {
        interval: 400
        running: drawer.open && !drawer.pinned && !hover.hovered
        onTriggered: Panels.close()
    }
}
