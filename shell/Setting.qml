// One line of the settings: name, control, and a way back to config.toml.
import QtQuick
import QtQuick.Layouts

RowLayout {
    id: setting
    property string name: ""
    property string detail: ""
    /// Its places in the configuration, for the way back.
    property var keys: []
    default property alias content: holder.data

    Layout.fillWidth: true
    spacing: 12

    ColumnLayout {
        Layout.preferredWidth: 230
        Layout.maximumWidth: 230
        spacing: 0
        Label { Layout.fillWidth: true; text: setting.name; color: Theme.foreground }
        Label { Layout.fillWidth: true; visible: text !== ""; text: setting.detail; color: Theme.muted; font { pixelSize: 11; bold: false } }
    }
    RowLayout { id: holder; Layout.fillWidth: true; spacing: 8 }
    Box {
        opacity: setting.keys.some(key => Config.changed(key)) ? 1 : 0
        enabled: opacity > 0
        implicitWidth: 24
        text: "↺"
        tint: Theme.muted
        onClicked: Config.unset(...setting.keys)
        Behavior on opacity { NumberAnimation { duration: Motion.quick } }
    }
}
