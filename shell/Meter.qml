// "CPU ████░░ 42%"; with `interactive` it is a slider.
import QtQuick
import QtQuick.Layouts

RowLayout {
    id: meter
    property string name: ""
    property string text: Math.round(value * 100) + "%"
    property real value: 0
    property bool interactive: false
    property bool warn: false
    signal moved(real value)
    signal nameClicked

    Layout.fillWidth: true
    spacing: 10

    Label {
        Layout.preferredWidth: 38
        text: meter.name
        color: meter.warn ? Theme.alert : Theme.accent
        MouseArea { anchors.fill: parent; enabled: meter.interactive; onClicked: meter.nameClicked() }
    }
    Rectangle {
        id: track
        Layout.fillWidth: true
        implicitHeight: meter.interactive ? 12 : 6
        radius: Math.min(Theme.radius, height / 2)
        color: Theme.surface
        Rectangle {
            width: parent.width * Math.max(0, Math.min(1, meter.value))
            height: parent.height
            radius: parent.radius
            color: meter.warn ? Theme.alert : Theme.accent
            Behavior on width { enabled: !drag.pressed; NumberAnimation { duration: Motion.leave; easing.type: Easing.OutCubic } }
        }
        MouseArea {
            id: drag
            anchors { fill: parent; margins: -6 }
            enabled: meter.interactive
            function set(x) { meter.moved(Math.max(0, Math.min(1, (x - 6) / track.width))); }
            onPressed: mouse => set(mouse.x)
            onPositionChanged: mouse => { if (pressed) set(mouse.x); }
            onWheel: wheel => meter.moved(Math.max(0, Math.min(1, meter.value + wheel.angleDelta.y / 120 * 0.05)))
        }
    }
    Label { Layout.preferredWidth: 46; horizontalAlignment: Text.AlignRight; text: meter.text }
}
