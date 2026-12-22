// An invisible strip along an edge of the screen that opens a hidden panel: by a
// tap, by a swipe that begins there, or when the pointer rests on it.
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
        /// Far enough inwards for a finger that means it.
        readonly property int swipe: 24
        property point from
        property bool swiped: false
        onPressed: mouse => { from = Qt.point(mouse.x, mouse.y); swiped = false; }
        // The finger leaves the strip at once, but its moves still come here.
        onPositionChanged: mouse => {
            if (!pressed || swiped) return;
            const dx = strip.edge === "left" ? mouse.x - from.x : from.x - mouse.x, dy = mouse.y - from.y;
            const inwards = strip.side ? dx : dy, along = Math.abs(strip.side ? dy : dx);
            if (inwards < swipe || inwards < along) return;
            swiped = true;
            Panels.open(strip.opens);
        }
        onClicked: if (!swiped) Panels.open(strip.opens)
    }
    // Only when the pointer rests there; a click opens at once.
    Timer {
        interval: 500
        running: area.containsMouse
        onTriggered: Panels.peek(strip.opens)
    }
}
