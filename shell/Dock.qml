// The dock at the bottom: always there, or when the pointer touches the edge.
import Quickshell
import Quickshell.Wayland
import QtQuick

PanelWindow {
    id: dock
    readonly property bool always: Look.dock === "always"
    readonly property bool out: always || hover.hovered || Panels.dock
    readonly property int gap: 6

    visible: Look.dock !== "never" && tasks.count > 0
    anchors.bottom: true
    implicitWidth: box.width + gap * 2
    implicitHeight: box.height + gap * 2
    color: "transparent"
    exclusionMode: ExclusionMode.Normal
    exclusiveZone: always ? box.height + gap : 0
    // Hidden, only the edge takes the pointer, or a little more above the bar.
    mask: Region { item: dock.out ? everything : strip }
    WlrLayershell.namespace: "sora-shell-dock"

    Spring { id: slide; target: dock.out ? 1 : 0; settle: dock.out ? Motion.enter : Motion.leave }
    Item { id: strip; anchors { left: parent.left; right: parent.right; bottom: parent.bottom } height: Look.bar && Look.position === "bottom" ? 6 : 2 }
    Item {
        id: everything
        anchors.fill: parent
        HoverHandler { id: hover }
        Rectangle {
            id: box
            anchors.horizontalCenter: parent.horizontalCenter
            y: dock.gap + (height + dock.gap) * (1 - slide.value)
            width: tasks.width + 12
            height: Look.dockSize + 12
            radius: Theme.radius
            color: Theme.panel
            border { width: Theme.border; color: Theme.outline }
            Tasks { id: tasks; anchors.centerIn: parent; size: Look.dockSize }
        }
    }
}
