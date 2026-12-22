// Settings: presets as small pictures of a desktop.
import Quickshell
import QtQuick
import QtQuick.Layouts

ColumnLayout {
    id: page
    spacing: 12

    GridLayout {
        Layout.fillWidth: true
        columns: 3
        columnSpacing: 12
        rowSpacing: 12
        Repeater {
            model: Config.presets
            Rectangle {
                id: card
                required property var modelData
                readonly property var look: modelData.settings.appearance ?? {}
                /// Without colours of its own it takes them from its wallpaper.
                readonly property var palette: modelData.settings.palette?.[Sora.scheme] ?? {}
                readonly property string picture: modelData.settings.wallpaper?.[Sora.scheme] ?? ""
                readonly property int corner: Math.min(12, (look.border_radius ?? 0) / 2)
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                implicitHeight: 176
                radius: Theme.radius
                color: over.containsMouse ? Theme.surface : "transparent"
                border { width: modelData.active ? 2 : 1; color: modelData.active ? Theme.accent : Theme.outline }
                Behavior on color { Tint {} }

                Rectangle {
                    id: preview
                    anchors { left: parent.left; right: parent.right; top: parent.top; margins: 8 }
                    height: 112
                    clip: true
                    color: card.palette.outline ?? Theme.outline
                    Image {
                        anchors.fill: parent
                        source: card.picture ? "file://" + card.picture.split("/").map(encodeURIComponent).join("/") : ""
                        sourceSize.width: 480
                        fillMode: Image.PreserveAspectCrop
                        asynchronous: true
                    }
                    component Pane: Rectangle {
                        property bool focused: false
                        radius: card.corner
                        color: Qt.alpha(card.palette.background ?? Theme.background, 0.9)
                        border { width: Math.max(1, (card.look.border_width ?? 2) / 2); color: focused ? card.palette.accent ?? Theme.accent : card.palette.surface ?? Theme.surface }
                    }
                    readonly property var bar: card.modelData.settings.shell?.bar ?? {}
                    readonly property string at: bar.position ?? "bottom"
                    readonly property bool upright: at === "left" || at === "right"
                    Rectangle {
                        id: strip
                        readonly property int away: Math.min(6, (preview.bar.margin ?? 0) / 2)
                        width: preview.upright ? 6 : parent.width - away * 2
                        height: preview.upright ? parent.height - away * 2 : 6
                        x: preview.at === "right" ? parent.width - width - away : away
                        y: preview.at === "bottom" || preview.upright && away === 0 ? parent.height - height - away : away
                        radius: away ? 3 : 0
                        color: Qt.alpha(card.palette.accent ?? Theme.accent, 0.7)
                    }
                    readonly property int room: 6 + strip.away
                    readonly property int gap: 3 + (card.look.gaps_in ?? 8) / 3
                    Pane {
                        id: big
                        focused: true
                        x: preview.gap + (preview.at === "left" ? preview.room : 0); y: preview.gap + (preview.at === "top" ? preview.room : 0)
                        width: parent.width * 0.58 - preview.gap; height: parent.height - preview.gap * 2 - (preview.upright ? 0 : preview.room)
                        Column {
                            anchors { fill: parent; margins: 8 }
                            spacing: 6
                            Repeater {
                                model: ["accent", "foreground", "muted", "color2", "accent_dim"]
                                Rectangle {
                                    required property string modelData
                                    required property int index
                                    width: big.width * [0.35, 0.7, 0.5, 0.62, 0.28][index]; height: 5; radius: 2
                                    color: card.palette[modelData] ?? Theme.muted
                                }
                            }
                        }
                    }
                    Pane { id: small; x: big.x + big.width + preview.gap; y: big.y; width: parent.width - x - preview.gap - (preview.at === "right" ? preview.room : 0); height: (big.height - preview.gap) * 0.55 }
                    Pane {
                        x: small.x; y: small.y + small.height + preview.gap; width: small.width; height: big.y + big.height - y
                        Row {
                            anchors.centerIn: parent
                            spacing: 4
                            Repeater {
                                model: 6
                                Rectangle { required property int index; width: 9; height: 9; radius: Math.min(card.corner, 4); color: card.palette["color" + (index + 1)] ?? Theme.muted }
                            }
                        }
                    }
                }
                Label {
                    id: title
                    anchors { left: parent.left; right: state.left; top: preview.bottom; margins: 8 }
                    text: card.modelData.name
                    color: Theme.accent
                }
                Label { id: state; anchors { right: parent.right; top: preview.bottom; margins: 8 } text: card.modelData.active ? "IN USE" : ""; color: Theme.muted; font.pixelSize: 11 }
                Label {
                    anchors { left: parent.left; right: parent.right; top: title.bottom; leftMargin: 8; rightMargin: 8; topMargin: 2 }
                    text: card.modelData.problem ?? card.modelData.settings.preset?.description ?? (card.modelData.own ? "Your own" : "")
                    color: card.modelData.problem ? Theme.alert : Theme.muted
                    font { pixelSize: 11; bold: false }
                }
                MouseArea { id: over; anchors.fill: parent; hoverEnabled: true; onClicked: Config.run("preset", "apply", card.modelData.name) }
            }
        }
    }
    Card {
        title: "SAVE HOW IT LOOKS NOW"
        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            Field {
                id: name
                hint: "Name: letters, digits, - and _"
                pattern: /^[A-Za-z0-9_-]{0,40}$/
            }
            Box {
                implicitHeight: 28
                text: "SAVE AS PRESET"
                onClicked: if (name.good && name.text) { Config.run("preset", "save", name.text.trim()); name.text = ""; }
            }
        }
        Label { Layout.fillWidth: true; wrapMode: Text.Wrap; text: "Colours, wallpapers, windows, bar, animations and font go to ~/.config/sora/presets."; color: Theme.muted; font { pixelSize: 11; bold: false } }
    }
    RowLayout {
        Layout.fillWidth: true
        Label { Layout.fillWidth: true; text: "Without a preset it looks as config.toml says."; color: Theme.muted; font.bold: false }
        Box { visible: Config.presets.some(preset => preset.active); text: "NO PRESET"; onClicked: Config.run("preset", "reset") }
    }
}
