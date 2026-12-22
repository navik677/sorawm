// The settings window. Every change is written to overrides.toml at once.
import Quickshell
import QtQuick
import QtQuick.Layouts

FloatingWindow {
    id: window
    title: "sora settings"
    implicitWidth: 960
    implicitHeight: 660
    // One size: sora lets such a window float.
    minimumSize: Qt.size(implicitWidth, implicitHeight)
    maximumSize: minimumSize
    color: Theme.panel
    onVisibleChanged: if (!visible) Panels.settings = false
    Component.onCompleted: Config.watched = true
    Component.onDestruction: Config.watched = false

    readonly property var pages: ["WELCOME", "PRESETS", "APPEARANCE", "BAR", "COLOURS & FONT", "ANIMATIONS", "DISPLAY & INPUT", "SLEEP & NIGHT", "SHELL & AI", "KEYBINDS"]
    property int page: Panels.welcome ? 0 : 1
    onPageChanged: view.contentY = 0

    RowLayout {
        anchors { fill: parent; margins: 14 }
        spacing: 14
        ColumnLayout {
            Layout.preferredWidth: 170
            Layout.maximumWidth: 170
            Layout.fillHeight: true
            spacing: 6
            Label { Layout.bottomMargin: 8; text: "SORA SETTINGS"; color: Theme.muted; font.pixelSize: 12 }
            Repeater {
                model: window.pages
                Box {
                    required property string modelData
                    required property int index
                    Layout.fillWidth: true
                    implicitHeight: 30
                    text: modelData
                    on: window.page === index
                    onClicked: window.page = index
                }
            }
            Item { Layout.fillHeight: true }
            Label {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                maximumLineCount: 8
                text: Config.problem || "Changes work at once and are kept in overrides.toml. ↺ goes back to config.toml, which is never written."
                color: Config.problem ? Theme.alert : Theme.muted
                font { pixelSize: 11; bold: false }
            }
        }
        Rectangle { Layout.fillHeight: true; implicitWidth: 1; color: Theme.outline }
        Flickable {
            id: view
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            contentHeight: stack.children[window.page]?.implicitHeight ?? 0
            Item {
                id: stack
                width: view.width - 10
                height: view.contentHeight
                WelcomePage { width: parent.width; visible: window.page === 0; onGo: page => window.page = page }
                PresetsPage { width: parent.width; visible: window.page === 1 }
                AppearancePage { width: parent.width; visible: window.page === 2 }
                BarPage { width: parent.width; visible: window.page === 3 }
                ColoursPage { width: parent.width; visible: window.page === 4 }
                AnimationsPage { width: parent.width; visible: window.page === 5 }
                InputPage { width: parent.width; visible: window.page === 6 }
                SleepPage { width: parent.width; visible: window.page === 7 }
                ShellPage { width: parent.width; visible: window.page === 8 }
                KeysPage { width: parent.width; visible: window.page === 9; window: window }
            }
            Rectangle {
                parent: view
                anchors.right: parent.right
                visible: view.contentHeight > view.height
                y: view.visibleArea.yPosition * view.height
                width: 4
                height: view.visibleArea.heightRatio * view.height
                radius: Math.min(Theme.radius, 2)
                color: Theme.outline
            }
        }
    }
}
