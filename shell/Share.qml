// A program wants to see the screen: xdg-desktop-portal-wlr asks through
// `sora-shell share`. Nothing is shared without a clear yes.
import Quickshell
import QtQuick
import QtQuick.Layouts

Drawer {
    id: share
    name: "share"
    edge: "center"
    panelWidth: 420
    panelHeight: column.implicitHeight + 28

    /// The pipe that waits for the answer.
    property string pipe: ""
    property var choices: []
    /// Of the buttons; the last one refuses.
    property int index: 0

    function ask(pipe, choices) {
        if (share.pipe) answer("");
        share.pipe = pipe;
        share.choices = choices.split("\n").filter(choice => choice);
        index = share.choices.length;
        Panels.query = "";
        Panels.pinned = true;
        Panels.current = name;
        column.forceActiveFocus();
    }
    function answer(choice) {
        if (!pipe) return;
        Quickshell.execDetached(["timeout", "5", "sh", "-c", 'printf "%s\n" "$2" >"$1"', "sh", pipe, choice]);
        pipe = "";
        if (open) Panels.close();
    }
    // Closed in any other way: no.
    onOpenChanged: if (!open) answer("")
    Timer { interval: 120000; running: share.pipe !== ""; onTriggered: share.answer("") }

    ColumnLayout {
        id: column
        width: parent.width
        spacing: 8
        focus: true
        Keys.onPressed: event => {
            const count = share.choices.length + 1;
            event.accepted = true;
            if ([Qt.Key_Up, Qt.Key_Left, Qt.Key_Backtab].includes(event.key)) share.index = (share.index + count - 1) % count;
            else if ([Qt.Key_Down, Qt.Key_Right, Qt.Key_Tab].includes(event.key)) share.index = (share.index + 1) % count;
            else if ([Qt.Key_Return, Qt.Key_Enter].includes(event.key)) share.answer(share.choices[share.index] ?? "");
            else event.accepted = false;
        }
        Label { text: "SHARE THE SCREEN?"; color: Theme.alert }
        Label { Layout.fillWidth: true; Layout.bottomMargin: 6; wrapMode: Text.Wrap; text: "A program wants to see what is on your screen."; font.bold: false }
        Repeater {
            model: share.choices.concat("")
            Box {
                required property string modelData
                required property int index
                Layout.fillWidth: true
                implicitHeight: 30
                text: modelData ? "SHARE " + modelData.replace(/^(Monitor|Window): */, "") : "REFUSE"
                on: share.index === index
                tint: modelData ? Theme.alert : Theme.accent
                onClicked: share.answer(modelData)
            }
        }
    }
}
