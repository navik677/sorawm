// An invisible strip along an edge of the screen that opens a hidden panel.
import Quickshell
import Quickshell.Wayland
import QtQuick

PanelWindow {
    id: strip
    required property string opens
    /// "left", "right" or "top".
    property string edge: "left"
    readonly property bool side: edge !== "top"

    visible: Theme.edges
    anchors { top: true; bottom: strip.side; left: strip.edge === "left"; right: strip.edge === "right" }
    // At the top only the middle: tabs and buttons of windows are up there too.
    // Never wider than the panel, or the pointer would open it from beside it.
    implicitWidth: side ? 2 : Math.min(860, (screen?.width ?? 1920) / 3)
    implicitHeight: 2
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
    // Only when the pointer rests there; a click opens at once.
    Timer {
        interval: 500
        running: area.containsMouse
        onTriggered: Panels.peek(strip.opens)
    }
}
