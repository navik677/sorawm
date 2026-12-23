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
    /// Only the text, no frame.
    property bool flat: false
    /// Beside the text at least.
    property real padding: 6
    property real maximumWidth: 10000
    /// Text on nothing but the wallpaper: with an edge, to be read on any picture.
    property bool bare: false
    signal clicked(var mouse)
    signal scrolled(int step)

    implicitWidth: Math.min(maximumWidth, label.implicitWidth + 14)
    implicitHeight: 22
    radius: Math.min(Theme.radius, height / 2)
    color: on ? tint : button && area.containsMouse ? Theme.surface : flat ? "transparent" : Theme.panel
    border { width: flat ? 0 : 1; color: on ? tint : Qt.darker(tint, 1.25) }
    Behavior on color { Tint {} }
    Behavior on border.color { Tint {} }

    Label {
        id: label
        anchors.centerIn: parent
        width: Math.min(implicitWidth, box.width - box.padding * 2)
        horizontalAlignment: Text.AlignHCenter
        style: box.bare && !box.on && !area.containsMouse ? Text.Outline : Text.Normal
        styleColor: Theme.background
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
