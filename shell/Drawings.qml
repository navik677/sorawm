// What was drawn on a screenshot. Vectors: sharp at every scale.
import QtQuick
import QtQuick.Shapes

Item {
    id: drawings
    /// { tool, colour, width, points: [Qt.point], text }
    property var shapes: []

    Repeater {
        model: drawings.shapes
        Item {
            id: item
            required property var modelData
            readonly property var points: modelData.points
            readonly property point from: points[0]
            readonly property point to: points[points.length - 1]
            readonly property string tool: modelData.tool
            /// An end of the head of an arrow, which is as long as the arrow allows.
            readonly property real head: tool === "arrow" ? Math.min(8 + modelData.width * 4, Math.hypot(to.x - from.x, to.y - from.y)) : 0
            function wing(side) {
                const angle = Math.atan2(to.y - from.y, to.x - from.x) + side;
                return Qt.point(to.x - head * Math.cos(angle), to.y - head * Math.sin(angle));
            }
            anchors.fill: parent

            Shape {
                anchors.fill: parent
                visible: ["pen", "arrow", "mark"].includes(item.tool)
                preferredRendererType: Shape.CurveRenderer
                opacity: item.tool === "mark" ? 0.4 : 1
                ShapePath {
                    strokeColor: item.modelData.colour
                    strokeWidth: item.modelData.width * (item.tool === "mark" ? 5 : 1)
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap
                    joinStyle: ShapePath.RoundJoin
                    PathPolyline { path: item.tool === "arrow" ? [item.from, item.to] : item.points }
                }
                ShapePath {
                    strokeColor: item.head ? item.modelData.colour : "transparent"
                    strokeWidth: item.modelData.width
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap
                    joinStyle: ShapePath.RoundJoin
                    PathPolyline { path: [item.wing(0.5), item.to, item.wing(-0.5)] }
                }
            }
            Rectangle {
                visible: item.tool === "box" || item.tool === "hide"
                x: Math.min(item.from.x, item.to.x)
                y: Math.min(item.from.y, item.to.y)
                width: Math.abs(item.to.x - item.from.x)
                height: Math.abs(item.to.y - item.from.y)
                // Filled, not blurred: blurred text can be read again.
                color: item.tool === "hide" ? item.modelData.colour : "transparent"
                border { width: item.tool === "box" ? item.modelData.width : 0; color: item.modelData.colour }
            }
            Text {
                visible: item.tool === "text"
                x: item.from.x
                y: item.from.y
                text: item.modelData.text ?? ""
                textFormat: Text.PlainText
                color: item.modelData.colour
                font { family: Theme.font; pixelSize: 10 + item.modelData.width * 4; bold: true }
            }
        }
    }
}
