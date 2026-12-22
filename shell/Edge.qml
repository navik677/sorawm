// An invisible strip along the edge of the screen that opens a hidden sidebar.
import Quickshell
import Quickshell.Wayland
import QtQuick

PanelWindow {
    id: strip
    required property string opens
    property bool right: false

    visible: Theme.edges
    anchors { top: true; bottom: true; left: !right; right: strip.right }
    implicitWidth: 2
    exclusionMode: ExclusionMode.Normal
    exclusiveZone: 0
    color: "transparent"
    // Not on the overlay layer: fullscreen windows and games keep their edges.
    WlrLayershell.layer: WlrLayer.Top
    WlrLayershell.namespace: "sora-shell-edge"
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.None

    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        onClicked: Panels.open(strip.opens)
    }
    // Not when the pointer only brushes the edge.
    Timer {
        interval: 120
        running: area.containsMouse
        onTriggered: Panels.peek(strip.opens)
    }
}
