// Settings: what a new user needs to know. Opened by itself after the first login.
import QtQuick
import QtQuick.Layouts

ColumnLayout {
    id: page
    spacing: 12
    signal go(int page)
    function show(combination) { return combination.toUpperCase().split("+").join(" + "); }
    onVisibleChanged: if (visible) Tools.look()

    Card {
        title: "WELCOME TO SORA"
        Label {
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            maximumLineCount: 6
            font.bold: false
            text: "Windows place themselves side by side. Rest the pointer at the left, right or top edge of the screen for a panel."
        }
        RowLayout {
            spacing: 8
            Box { implicitHeight: 28; text: "CHOOSE A LOOK"; on: true; onClicked: page.go(1) }
            Box { implicitHeight: 28; text: "ALL KEYS"; onClicked: page.go(9) }
            Box { implicitHeight: 28; text: "LIGHT / DARK"; onClicked: Config.toggleTheme() }
        }
    }
    Card {
        title: "FIRST KEYS"
        Repeater {
            // As they are bound now; what is not bound is not shown.
            model: ["Terminal", "Launcher", "close", "switchernext", "Right panel", "Left panel", "Settings", "Screenshot of a part", "Choose a wallpaper", "togglefloating", "workspace 0", "movetoworkspace 0", "lock", "Session menu"]
                .map(does => Config.binds.find(bind => bind.does === does)).filter(bind => bind)
            RowLayout {
                required property var modelData
                spacing: 12
                Label { Layout.preferredWidth: 190; text: page.show(parent.modelData.combination); color: Theme.accent }
                Label {
                    font.bold: false
                    text: ({ close: "Close the window", switchernext: "Go through the windows", togglefloating: "Let the window float", "workspace 0": "Go to workspace 1", "movetoworkspace 0": "Take the window to workspace 1", lock: "Lock the screen" })[parent.modelData.does] ?? parent.modelData.does
                }
            }
        }
    }
    Card {
        title: "NOT INSTALLED"
        visible: missing.count > 0
        Repeater {
            id: missing
            model: !Tools.known ? [] : [
                ["grim", "grim", "screenshots"], ["wl-copy", "wl-clipboard", "copying screenshots and colours"], ["cliphist", "cliphist", "clipboard history"],
                ["wf-recorder", "wf-recorder", "screen recording"], ["playerctl", "playerctl", "media keys"], ["brightnessctl", "brightnessctl", "brightness"],
                ["swaybg", "swaybg", "wallpaper"], ["tesseract", "tesseract", "text in screenshots"], ["zbarimg", "zbar", "QR codes in screenshots"]
            ].filter(([program]) => !Tools.has(program))
            RowLayout {
                required property var modelData
                spacing: 12
                Label { Layout.preferredWidth: 190; text: parent.modelData[1]; color: Theme.accentDim }
                Label { text: parent.modelData[2]; font.bold: false; color: Theme.muted }
            }
        }
    }
}
