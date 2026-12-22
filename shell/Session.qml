import Quickshell
import QtQuick

Drawer {
    id: session
    name: "session"
    panelWidth: row.implicitWidth + 28
    panelHeight: 92
    property int index: 0

    readonly property var entries: [
        { key: "L", text: "Lock", run: [Sora.cli, "lock"] },
        // Asleep only behind a lock screen.
        { key: "S", text: "Suspend", run: ["sh", "-c", '"$1" lock; sleep 1; exec systemctl suspend', "sh", Sora.cli] },
        { key: "O", text: "Log out", run: [Sora.cli, "exit"] },
        { key: "R", text: "Reboot", run: ["systemctl", "reboot"] },
        { key: "P", text: "Power off", run: ["systemctl", "poweroff"] }
    ]
    function use(entry) {
        Panels.close();
        Quickshell.execDetached(entry.run);
    }
    onOpenChanged: if (open) { index = 0; row.forceActiveFocus(); }

    Row {
        id: row
        anchors.centerIn: parent
        spacing: 8
        focus: true
        Keys.onPressed: event => {
            const count = session.entries.length;
            event.accepted = true;
            if ([Qt.Key_Left, Qt.Key_Backtab].includes(event.key)) session.index = (session.index + count - 1) % count;
            else if ([Qt.Key_Right, Qt.Key_Tab].includes(event.key)) session.index = (session.index + 1) % count;
            else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) session.use(session.entries[session.index]);
            else if (event.key === Qt.Key_Escape) Panels.close();
            else {
                // The letter only selects: one slip must not switch off the computer.
                const at = session.entries.findIndex(entry => entry.key === event.text.toUpperCase());
                if (at >= 0) session.index = at;
                else event.accepted = false;
            }
        }
        Repeater {
            model: session.entries
            Rectangle {
                id: entry
                required property var modelData
                required property int index
                readonly property bool selected: index === session.index
                readonly property color tint: index > 2 ? Theme.alert : Theme.accent
                width: 104
                height: 64
                radius: Theme.radius
                color: selected ? Theme.surface : "transparent"
                border { width: selected ? Theme.border : 1; color: selected ? tint : Theme.outline }
                Column {
                    anchors.centerIn: parent
                    spacing: 4
                    Label { anchors.horizontalCenter: parent.horizontalCenter; text: entry.modelData.key; font.pixelSize: 20; color: entry.tint }
                    Label { anchors.horizontalCenter: parent.horizontalCenter; text: entry.modelData.text; font.pixelSize: 12 }
                }
                MouseArea {
                    anchors.fill: parent
                    hoverEnabled: true
                    onEntered: session.index = entry.index
                    onClicked: session.use(entry.modelData)
                }
            }
        }
    }
}
