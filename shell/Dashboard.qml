// The left sidebar: system load and AI.
import QtQuick
import QtQuick.Layouts

Drawer {
    id: dashboard
    name: "dashboard"
    edge: "left"
    panelWidth: 340
    panelHeight: column.implicitHeight + 28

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
                Meter { name: "CPU"; value: System.cpu / 100; warn: System.cpu > 90 }
                Meter { name: "MEM"; value: System.memoryTotal ? System.memoryUsed / System.memoryTotal : 0; text: System.memoryUsed.toFixed(1) + "G"; warn: value > 0.9 }
                Meter { visible: System.disk >= 0; name: "DISK"; value: System.disk / 100; warn: System.disk > 90 }
                Meter { visible: System.temperature >= 0; name: "TEMP"; value: System.temperature / 100; text: System.temperature + "°"; warn: System.temperature > 85 }
                Meter { visible: System.charge >= 0; name: System.charging ? "CHR" : "BAT"; value: System.charge / 100; warn: System.charge <= 15 && !System.charging }
            }

            Card {
                visible: Ai.url !== "" || !!Ai.claude || !!Ai.opencode || Ai.keyFile !== ""
                title: "AI"
                component Row: RowLayout {
                    property alias name: left.text
                    property alias text: right.text
                    property alias tint: left.color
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
