// The left sidebar: system load, network traffic, busiest programs and AI.
import QtQuick
import QtQuick.Layouts

Drawer {
    id: dashboard
    name: "dashboard"
    edge: "left"
    panelWidth: 340
    panelHeight: column.implicitHeight + 28

    Binding { target: Processes; property: "active"; value: dashboard.open }
    function duration(seconds) {
        const days = Math.floor(seconds / 86400), hours = Math.floor(seconds % 86400 / 3600), minutes = Math.floor(seconds % 3600 / 60);
        return (days ? days + "d " : "") + (days || hours ? hours + "h " : "") + minutes + "m";
    }
    onOpenChanged: if (open) { Ai.now = new Date(); Ai.refresh(); }

    Flickable {
        anchors.fill: parent
        contentHeight: column.implicitHeight
        boundsBehavior: Flickable.StopAtBounds
        ColumnLayout {
            id: column
            width: parent.width
            spacing: 10

            Card {
                title: "SYSTEM"
                Graph { Layout.fillWidth: true; values: System.cpuHistory; most: 100 }
                Meter { name: "CPU"; value: System.cpu / 100; warn: System.cpu > 90 }
                Meter { visible: System.gpu >= 0; name: "GPU"; value: System.gpu / 100; warn: System.gpu > 95 }
                Meter { name: "MEM"; value: System.memoryTotal ? System.memoryUsed / System.memoryTotal : 0; text: System.memoryUsed.toFixed(1) + "G"; warn: value > 0.9 }
                Meter { visible: System.disk >= 0; name: "DISK"; value: System.disk / 100; warn: System.disk > 90 }
                Meter { visible: System.temperature >= 0; name: "TEMP"; value: System.temperature / 100; text: System.temperature + "°"; warn: System.temperature > 85 }
                Meter { visible: System.charge >= 0; name: System.charging ? "CHR" : "BAT"; value: System.charge / 100; warn: System.charge <= 15 && !System.charging }
                Row { name: "up " + dashboard.duration(System.uptime); tint: Theme.muted; text: "load " + System.load.toFixed(2) }
            }

            Card {
                title: "NETWORK"
                Graph {
                    Layout.fillWidth: true
                    values: System.receivedHistory
                    others: System.sentHistory
                    // Background noise must not look like a download.
                    most: Math.max(100000, ...values, ...others)
                }
                Row { name: "↓ " + System.size(System.received) + "/s"; text: "↑ " + System.size(System.sent) + "/s"; other: Theme.muted }
            }

            Card {
                title: "PROCESSES"
                spacing: 4
                Repeater {
                    // Always five rows: the panel must not change its height all the time.
                    model: 5
                    RowLayout {
                        required property int index
                        readonly property var program: Processes.busiest[index]
                        Layout.fillWidth: true
                        Label { Layout.fillWidth: true; text: parent.program?.name ?? (parent.index ? "" : "Measuring…"); color: Theme.accent }
                        Label { Layout.preferredWidth: 54; horizontalAlignment: Text.AlignRight; text: parent.program ? System.size(parent.program.memory) : ""; color: Theme.muted }
                        Label { Layout.preferredWidth: 54; horizontalAlignment: Text.AlignRight; text: parent.program ? parent.program.cpu.toFixed(1) + "%" : "" }
                    }
                }
            }

            Card {
                visible: Ai.url !== "" || !!Ai.claude || !!Ai.opencode || Ai.keyFile !== ""
                title: "AI"
                component Row: RowLayout {
                    property alias name: left.text
                    property alias text: right.text
                    property alias tint: left.color
                    property alias other: right.color
                    Layout.fillWidth: true
                    Label { id: left; color: Theme.accent; Layout.maximumWidth: 215 }
                    Label { id: right; Layout.fillWidth: true; horizontalAlignment: Text.AlignRight }
                }
                Row {
                    visible: Ai.url !== ""
                    name: (Ai.status === "up" ? "● " : "○ ") + Ai.name
                    tint: Ai.tint
                    text: Ai.status === "up" ? "online" : Ai.status === "down" ? "offline" : "…"
                }
                Row { visible: !!Ai.claude; name: "Claude"; text: Ai.claude ? Ai.short(Ai.claude.tokens) + " tok, " + Ai.claude.sessions + " ses" : "" }
                Row { visible: Ai.reset > 0; name: "  reset"; tint: Theme.muted; text: visible ? Ai.untilReset() : "" }
                Row {
                    visible: !!Ai.opencode
                    name: "opencode"
                    text: Ai.opencode ? Ai.short(Ai.opencode.tokens) + " tok" + (Ai.opencode.cost > 0 ? ", $" + Ai.opencode.cost.toFixed(2) : "") : ""
                }
                Row {
                    visible: Ai.keyFile !== ""
                    name: "OpenRouter"
                    text: Ai.openrouterError || (!Ai.openrouter ? "…" : (Ai.openrouter.left === null ? "no limit" : "$" + Ai.openrouter.left.toFixed(2) + " left") + ", $" + Ai.openrouter.today.toFixed(2) + " today")
                }
            }
        }
    }
}
