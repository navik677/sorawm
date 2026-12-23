// The bar at one edge of the screen; `Look` says where and how.
import Quickshell
import Quickshell.Wayland
import QtQuick

PanelWindow {
    id: bar
    visible: Panels.bar
    anchors {
        top: Look.position !== "bottom"
        bottom: Look.position !== "top"
        left: Look.position !== "right"
        right: Look.position !== "left"
    }
    margins {
        top: Look.position === "bottom" ? 0 : Look.margin
        bottom: Look.position === "top" ? 0 : Look.margin
        left: Look.position === "right" ? 0 : Look.margin
        right: Look.position === "left" ? 0 : Look.margin
    }
    implicitHeight: Look.size
    implicitWidth: Look.size
    exclusiveZone: Look.size
    color: "transparent"
    WlrLayershell.namespace: "sora-shell-bar"

    /// Along the bar.
    readonly property real length: Look.vertical ? height : width
    readonly property int edge: Look.style === "solid" || Look.style === "islands" ? 0 : 3

    component Group: Item {
        id: group
        required property string name
        /// Space for the whole group.
        property real room: 0
        readonly property bool island: Look.style === "islands" && grid.width > 0 && grid.height > 0
        readonly property int pad: Look.style === "islands" || Look.style === "solid" ? 6 : 0
        readonly property real span: Look.vertical ? height : width
        /// What the others need, without the title that takes the rest.
        readonly property real others: {
            let sum = pad * 2;
            for (let i = 0; i < modules.count; i++) {
                const item = modules.itemAt(i);
                if (item?.visible && item.modelData !== "title") sum += item.width + Look.spacing;
            }
            return sum;
        }
        width: Look.vertical ? Look.size : grid.width + pad * 2
        height: Look.vertical ? grid.height + pad * 2 : Look.size
        Rectangle {
            anchors.fill: parent
            visible: group.island
            radius: Math.min(Theme.radius, Look.size / 2)
            color: Qt.alpha(Theme.background, Look.opacity)
            border { width: 1; color: Theme.outline }
        }
        Grid {
            id: grid
            anchors.centerIn: parent
            columns: Look.vertical ? 1 : 99
            spacing: Look.spacing
            horizontalItemAlignment: Grid.AlignHCenter
            verticalItemAlignment: Grid.AlignVCenter
            move: Transition { NumberAnimation { properties: "x,y"; duration: Motion.leave; easing.type: Easing.OutCubic } }
            Repeater {
                id: modules
                model: Look.order[group.name]
                BarModule { room: group.room - group.others }
            }
        }
    }

    Rectangle {
        anchors.fill: parent
        visible: Look.style === "solid"
        // At the edge of the screen corners would only leave holes.
        radius: Look.margin ? Math.min(Theme.radius, Look.size / 2) : 0
        color: Qt.alpha(Theme.background, Look.opacity)
        border { width: Look.margin ? 1 : 0; color: Theme.outline }
    }
    Group {
        id: left
        name: "left"
        x: Look.vertical ? 0 : bar.edge
        y: Look.vertical ? bar.edge : 0
        room: middle.start - bar.edge - 12
    }
    Group {
        id: middle
        name: "middle"
        // Centered as long as the last group leaves room.
        readonly property real start: Math.min((bar.length - span) / 2, bar.length - bar.edge - right.span - span - 8)
        x: Look.vertical ? 0 : start
        y: Look.vertical ? start : 0
        room: bar.length / 3
    }
    Group {
        id: right
        name: "right"
        x: Look.vertical ? 0 : bar.length - span - bar.edge
        y: Look.vertical ? bar.length - span - bar.edge : 0
        room: bar.length / 3
    }
}
