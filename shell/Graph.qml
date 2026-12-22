// The last minutes as an area; a second series is a line above it.
import QtQuick
import QtQuick.Shapes

Rectangle {
    id: graph
    property var values: []
    property var others: []
    /// What reaches the top.
    property real most: 1
    /// Points from edge to edge; younger ones are on the right.
    property int length: System.span

    implicitHeight: 44
    radius: Math.min(Theme.radius, 6)
    color: Qt.alpha(Theme.surface, 0.4)
    clip: true

    function points(series, closed) {
        if (series.length < 2) return [];
        const step = width / (length - 1), from = width - (series.length - 1) * step;
        const line = series.map((value, i) => Qt.point(from + i * step, height - 1 - (height - 3) * Math.min(1, value / most)));
        return closed ? [Qt.point(from, height)].concat(line, [Qt.point(width, height)]) : line;
    }
    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        ShapePath { strokeWidth: -1; fillColor: Qt.alpha(Theme.accent, 0.25); PathPolyline { path: graph.points(graph.values, true) } }
        ShapePath { strokeWidth: 1.5; strokeColor: Theme.accent; fillColor: "transparent"; PathPolyline { path: graph.points(graph.values, false) } }
        ShapePath { strokeWidth: 1.5; strokeColor: Theme.muted; fillColor: "transparent"; PathPolyline { path: graph.points(graph.others, false) } }
    }
}
