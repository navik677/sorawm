import Quickshell
import Quickshell.Io
import QtQuick

Drawer {
    id: session
    name: "session"
    panelWidth: row.implicitWidth + 28
    panelHeight: 92
    property int index: 0

    /// The kernel, the swap and the rights allow it.
    property bool hibernates: false
    Process {
        running: true
        command: ["busctl", "call", "org.freedesktop.login1", "/org/freedesktop/login1", "org.freedesktop.login1.Manager", "CanHibernate"]
        stdout: StdioCollector { onStreamFinished: session.hibernates = text.includes('"yes"') }
    }

    readonly property var entries: [
        { key: "L", text: "Lock", run: [Sora.cli, "lock"] },
        // Asleep only behind a lock screen.
        { key: "S", text: "Suspend", run: ["sh", "-c", '"$1" lock; sleep 1; exec systemctl suspend', "sh", Sora.cli] },
        { key: "H", text: "Hibernate", hidden: !hibernates, run: ["sh", "-c", '"$1" lock; sleep 1; exec systemctl hibernate', "sh", Sora.cli] },
        { key: "O", text: "Log out", run: [Sora.cli, "exit"] },
        { key: "R", text: "Reboot", danger: true, run: ["systemctl", "reboot"] },
        { key: "P", text: "Power off", danger: true, run: ["systemctl", "poweroff"] }
    ].filter(entry => !entry.hidden)
    function use(entry) {
        Panels.close();
        Quickshell.execDetached(entry.run);
    }
    onOpenChanged: if (open) { index = 0; row.forceActiveFocus(); }

    // The selection glides from one to the next.
    Rectangle {
        x: row.x + place.value
        y: row.y
        width: 104
        height: 64
        radius: Theme.radius
        color: Theme.surface
        border { width: Theme.border; color: session.entries[session.index]?.danger ? Theme.alert : Theme.accent }
        Behavior on border.color { Tint {} }
        Spring { id: place; target: session.index * (104 + row.spacing); settle: Motion.leave; precision: 0.3; still: session.shown === 0 }
    }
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
                readonly property color tint: modelData.danger ? Theme.alert : Theme.accent
                width: 104
                height: 64
                radius: Theme.radius
                color: "transparent"
                border { width: 1; color: Theme.outline }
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
