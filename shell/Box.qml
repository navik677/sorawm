// The basic element: a small outlined box with text, optionally a button.
import QtQuick

Rectangle {
    id: box
    property alias text: label.text
    property alias label: label
    property color tint: Theme.accent
    property bool button: true
    /// Filled, for something that is switched on.
    property bool on: false
    property real maximumWidth: 10000
    signal clicked(var mouse)
    signal scrolled(int step)

    implicitWidth: Math.min(maximumWidth, label.implicitWidth + 14)
    implicitHeight: 22
    radius: Math.min(Theme.radius, height / 2)
    color: on ? tint : button && area.containsMouse ? Theme.surface : Theme.panel
    border { width: 1; color: on ? tint : Qt.darker(tint, 1.25) }
    Behavior on color { Tint {} }
    Behavior on border.color { Tint {} }

    Label {
        id: label
        anchors.centerIn: parent
        width: Math.min(implicitWidth, box.width - 12)
        color: box.on ? Theme.background : box.tint
        Behavior on color { Tint {} }
    }
    MouseArea {
        id: area
        property real travel: 0
        anchors.fill: parent
        enabled: box.button
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
        onClicked: mouse => box.clicked(mouse)
        onWheel: wheel => {
            travel += wheel.angleDelta.y;
            // Touchpads report a notch in many small parts.
            while (Math.abs(travel) >= 120) {
                box.scrolled(Math.sign(travel));
                travel -= Math.sign(travel) * 120;
            }
        }
    }
}
