// A line of text; Enter or leaving it accepts.
import QtQuick
import QtQuick.Layouts

Rectangle {
    id: field
    property string value: ""
    property string hint: ""
    /// Anything else is not accepted.
    property var pattern: /^/
    readonly property bool good: pattern.test(input.text.trim())
    property alias text: input.text
    signal accepted(string text)

    function accept() {
        const text = input.text.trim();
        if (good && text !== value) accepted(text);
    }

    Layout.fillWidth: true
    implicitHeight: 28
    radius: Math.min(Theme.radius, 8)
    color: "transparent"
    border { width: 1; color: !good ? Theme.alert : input.activeFocus ? Theme.accent : Theme.outline }
    Behavior on border.color { Tint {} }

    onValueChanged: if (!input.activeFocus) input.text = value
    TextInput {
        id: input
        anchors { fill: parent; leftMargin: 8; rightMargin: 8 }
        verticalAlignment: TextInput.AlignVCenter
        clip: true
        text: field.value
        color: Theme.foreground
        selectionColor: Theme.accentDim
        selectByMouse: true
        font { family: Theme.font; pixelSize: 13 }
        onEditingFinished: field.accept()
        Label { visible: !input.text; anchors.verticalCenter: parent.verticalCenter; text: field.hint; color: Theme.muted; font.bold: false }
    }
}
