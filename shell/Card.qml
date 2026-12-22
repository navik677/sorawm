// A titled group inside a panel.
import QtQuick
import QtQuick.Layouts

Rectangle {
    id: card
    property string title: ""
    default property alias content: column.data
    property alias spacing: column.spacing

    Layout.fillWidth: true
    implicitHeight: column.implicitHeight + 24
    radius: Theme.radius
    color: "transparent"
    border { width: 1; color: Theme.outline }

    ColumnLayout {
        id: column
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: 12 }
        spacing: 8
        Label { visible: card.title !== ""; text: card.title; color: Theme.muted; font.pixelSize: 12 }
    }
}
