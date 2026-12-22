// Draws on a chosen part of the screen.
import QtQuick

Item {
    id: area
    readonly property var tools: ["pen", "arrow", "box", "mark", "text", "hide"]
    readonly property var colours: ["#ff4d4d", "#ffd23f", "#4dd16a", "#4c9cff", "#ffffff", "#101010"]
    property string tool: "pen"
    property color colour: colours[0]
    property bool thick: false
    property var shapes: []
    /// The one under the pointer, not in `shapes` yet.
    property var current: null

    function undo() { shapes = shapes.slice(0, -1); }
    function finishText() {
        if (writing.visible && writing.text) shapes = shapes.concat({ tool: "text", colour: String(colour), width: writing.size, points: [Qt.point(writing.x, writing.y)], text: writing.text });
        if (!writing.visible) return;
        writing.visible = false;
        writing.text = "";
        written();
    }
    /// The keys are free again.
    signal written
    onToolChanged: finishText()

    clip: true
    Drawings { anchors.fill: parent; shapes: area.current ? area.shapes.concat(area.current) : area.shapes }
    MouseArea {
        anchors.fill: parent
        cursorShape: area.tool === "text" ? Qt.IBeamCursor : Qt.CrossCursor
        preventStealing: true
        onPressed: mouse => {
            area.finishText();
            const at = Qt.point(mouse.x, mouse.y);
            if (area.tool === "text") {
                writing.x = mouse.x;
                writing.y = mouse.y - writing.font.pixelSize / 2;
                writing.visible = true;
                writing.forceActiveFocus();
                return;
            }
            area.current = { tool: area.tool, colour: String(area.colour), width: area.thick ? 6 : 3, points: [at, at] };
        }
        onPositionChanged: mouse => {
            if (!area.current) return;
            const at = Qt.point(mouse.x, mouse.y), line = area.tool === "pen" || area.tool === "mark";
            area.current = Object.assign({}, area.current, { points: line ? area.current.points.concat(at) : [area.current.points[0], at] });
        }
        onReleased: {
            const done = area.current;
            area.current = null;
            const [a, b] = [done?.points[0], done?.points[done.points.length - 1]];
            // A click with a box is no box.
            if (done && (done.points.length > 2 || Math.hypot(a.x - b.x, a.y - b.y) > 3)) area.shapes = area.shapes.concat(done);
        }
    }
    TextInput {
        id: writing
        readonly property int size: area.thick ? 6 : 3
        visible: false
        color: area.colour
        font { family: Theme.font; pixelSize: 10 + size * 4; bold: true }
        onAccepted: area.finishText()
        Keys.onEscapePressed: { text = ""; area.finishText(); }
    }
}
