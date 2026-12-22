import Quickshell
import Quickshell.Services.SystemTray
import Quickshell.Wayland
import Quickshell.Widgets
import QtQuick

PanelWindow {
    id: bar
    anchors { bottom: true; left: true; right: true }
    implicitHeight: 28
    exclusiveZone: 28
    color: "transparent"
    WlrLayershell.namespace: "sora-shell-bar"

    SystemClock { id: clock; precision: SystemClock.Minutes }

    // Workspaces: the active one plus every occupied one.
    Row {
        id: left
        anchors { left: parent.left; leftMargin: 3; verticalCenter: parent.verticalCenter }
        spacing: 4
        add: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Motion.quick } }
        // Also finishes an `add` it interrupts.
        move: Transition {
            NumberAnimation { property: "x"; duration: Motion.leave; easing.type: Easing.OutCubic }
            NumberAnimation { property: "opacity"; to: 1; duration: Motion.quick }
        }
        Repeater {
            model: Sora.count
            Box {
                required property int index
                visible: index === Sora.active || Sora.occupied.includes(index)
                implicitWidth: 34
                text: String(index + 1)
                on: index === Sora.active
                tint: on ? Theme.accent : Theme.accentDim
                onClicked: Sora.call("workspace", index)
                onScrolled: step => {
                    const used = [...new Set(Sora.occupied.concat(Sora.active))].sort((a, b) => a - b);
                    const next = used[used.indexOf(Sora.active) - step];
                    if (next !== undefined) Sora.call("workspace", next);
                }
            }
        }
        Box {
            visible: Sora.title !== ""
            button: false
            text: Sora.title
            tint: Theme.muted
            maximumWidth: Math.max(0, middle.x - x - left.x - 12)
        }
    }

    Row {
        id: middle
        // Centered as long as the right side leaves room.
        x: Math.min((bar.width - width) / 2, right.x - width - 8)
        anchors.verticalCenter: parent.verticalCenter
        spacing: 4
        Box { text: Qt.locale("en_US").toString(clock.date, "ddd dd MMM"); onClicked: Panels.toggle("top") }
        Box { text: Qt.formatTime(clock.date, "HH:mm"); tint: Theme.accentDim; onClicked: Panels.toggle("top") }
    }

    Row {
        id: right
        anchors { right: parent.right; rightMargin: 3; verticalCenter: parent.verticalCenter }
        spacing: 4

        Repeater {
            model: SystemTray.items
            Rectangle {
                id: item
                required property SystemTrayItem modelData
                width: 26
                height: 22
                radius: Math.min(Theme.radius, height / 2)
                color: hover.containsMouse ? Theme.surface : Theme.panel
                border { width: 1; color: Theme.outline }
                Behavior on color { Tint {} }
                IconImage { anchors.centerIn: parent; implicitSize: 14; source: item.modelData.icon }
                QsMenuAnchor { id: menu; menu: item.modelData.menu; anchor.item: item; anchor.edges: Edges.Top | Edges.Left; anchor.gravity: Edges.Top | Edges.Right }
                MouseArea {
                    id: hover
                    anchors.fill: parent
                    hoverEnabled: true
                    acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
                    onClicked: mouse => {
                        if (item.modelData.hasMenu && (mouse.button === Qt.RightButton || item.modelData.onlyMenu)) menu.open();
                        else if (mouse.button === Qt.MiddleButton) item.modelData.secondaryActivate();
                        else item.modelData.activate();
                    }
                }
            }
        }
        Box {
            visible: Recorder.running
            text: "REC"
            on: true
            tint: Theme.alert
            onClicked: Recorder.toggle()
        }
        Box {
            visible: Sora.keyboard !== ""
            text: Sora.keyboard.toUpperCase()
            tint: Sora.caps ? Theme.alert : Theme.accent
            onClicked: Sora.call("keyboard", "next")
        }
        Box {
            // P1 saver, P2 balanced, P3 performance.
            text: "P" + (System.profile === "Performance" ? 3 : System.profile === "Balanced" ? 2 : 1)
            onClicked: System.nextProfile()
        }
        Box {
            visible: Ai.url !== ""
            text: Ai.status === "up" ? "AI ●" : "AI ○"
            tint: Ai.tint
            onClicked: Panels.toggle("dashboard")
        }
        Box { text: "CPU " + System.cpu + "%"; onClicked: Panels.toggle("dashboard") }
        Box { text: "MEM " + System.memoryUsed.toFixed(1) + "G"; onClicked: Panels.toggle("dashboard") }
        Box {
            visible: System.charge >= 0
            text: (System.charging ? "CHR " : "BAT ") + System.charge + "%"
            tint: System.charge <= 15 && !System.charging ? Theme.alert : Theme.accent
            onClicked: Panels.toggle("dashboard")
        }
        Box {
            visible: System.brightness >= 0
            text: "BRI " + Math.round(System.brightness * 100) + "%"
            onClicked: Panels.toggle("sidebar")
            onScrolled: step => System.setBrightness(System.brightness + step * 0.05)
        }
        Box {
            text: !System.output ? "VOL --" : System.output.muted ? "MUTED" : "VOL " + Math.round(System.output.volume * 100) + "%"
            tint: Theme.accentDim
            onClicked: mouse => {
                if (mouse.button === Qt.LeftButton) Panels.toggle("sidebar");
                else if (System.output) System.output.muted = !System.output.muted;
            }
            onScrolled: step => { if (System.output) System.setVolume(System.output, System.output.volume + step * 0.05); }
        }
        Box {
            text: System.network || "OFFLINE"
            maximumWidth: 120
            tint: System.network ? Theme.accentDim : Theme.alert
            onClicked: Panels.toggle("sidebar")
        }
        Box {
            readonly property int count: Notifications.all.length
            text: Notifications.silent ? "DND" : "MSG " + count
            tint: count && !Notifications.silent ? Theme.accent : Theme.accentDim
            onClicked: mouse => {
                if (mouse.button === Qt.LeftButton) Panels.toggle("sidebar");
                else Notifications.silent = !Notifications.silent;
            }
        }
        Box { text: "PWR"; tint: Theme.accentDim; onClicked: Panels.toggle("session") }
    }
}
