// The pixels around the pointer, enlarged, and the colour in the middle.
import QtQuick

Rectangle {
    id: loupe
    property Image picture
    property real ratio: 1
    property size room
    property string colour: "#000000"
    property bool ready: false
    /// Somebody pointed at something.
    property bool wanted: false
    readonly property int cells: 11
    readonly property int cell: 12
    property point at

    function look(x, y) {
        wanted = true;
        at = Qt.point(x, y);
        pixels.requestPaint();
    }

    width: cells * cell + 16
    height: width + 26
    x: at.x + 24 + width > room.width ? at.x - 24 - width : at.x + 24
    y: Math.max(8, Math.min(room.height - height - 8, at.y - height / 2))
    radius: Theme.radius
    color: Theme.panel
    border { width: Theme.border; color: Theme.accent }

    Canvas {
        id: pixels
        x: 8
        y: 8
        width: loupe.cells * loupe.cell
        height: width
        renderStrategy: Canvas.Immediate
        onPaint: {
            const context = getContext("2d");
            if (!loupe.visible && !loupe.wanted || !loupe.picture || loupe.picture.status !== Image.Ready) return;
            const middle = Math.floor(loupe.cells / 2);
            const left = Math.floor(loupe.at.x * loupe.ratio) - middle, top = Math.floor(loupe.at.y * loupe.ratio) - middle;
            context.reset();
            context.imageSmoothingEnabled = false;
            context.fillStyle = "#000000";
            context.fillRect(0, 0, width, height);
            // Only what is inside the picture: at its edges the rest stays black.
            const x = Math.max(0, left), y = Math.max(0, top);
            const across = Math.min(loupe.picture.implicitWidth, left + loupe.cells) - x, down = Math.min(loupe.picture.implicitHeight, top + loupe.cells) - y;
            if (across <= 0 || down <= 0) return;
            context.drawImage(loupe.picture, x, y, across, down, (x - left) * loupe.cell, (y - top) * loupe.cell, across * loupe.cell, down * loupe.cell);
            const point = (middle + 0.5) * loupe.cell;
            const data = context.getImageData(Math.round(point), Math.round(point), 1, 1).data;
            loupe.colour = "#" + [data[0], data[1], data[2]].map(part => part.toString(16).padStart(2, "0")).join("");
            loupe.ready = true;
        }
    }
    Rectangle {
        // The one that counts.
        x: 8 + Math.floor(loupe.cells / 2) * loupe.cell - 1
        y: x
        width: loupe.cell + 2
        height: width
        color: "transparent"
        border { width: 2; color: Qt.color(loupe.colour).hslLightness > 0.5 ? "#000000" : "#ffffff" }
    }
    Row {
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 7 }
        spacing: 8
        Rectangle { width: 16; height: 16; radius: Math.min(Theme.radius, 4); color: loupe.colour; border { width: 1; color: Theme.outline } }
        Label { text: loupe.colour }
    }
}
