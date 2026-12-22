// A few values to choose from, one of them on.
import QtQuick
import QtQuick.Layouts

RowLayout {
    id: choice
    /// { text, value }
    property var options: []
    property var value
    signal chosen(var value)

    Layout.fillWidth: true
    spacing: 4
    Repeater {
        model: choice.options
        Box {
            required property var modelData
            Layout.fillWidth: true
            Layout.preferredWidth: 1
            Layout.maximumWidth: 120
            implicitHeight: 26
            padding: 2
            text: modelData.text
            on: modelData.value === choice.value
            onClicked: choice.chosen(modelData.value)
        }
    }
    Item { visible: choice.options.length < 4; Layout.fillWidth: true; Layout.preferredWidth: 0.01 }
}
