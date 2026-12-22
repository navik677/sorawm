// The left sidebar: time, calendar, media, system load, weather.
import Quickshell
import Quickshell.Services.Mpris
import Quickshell.Widgets
import QtQuick
import QtQuick.Layouts

Drawer {
    id: dashboard
    name: "dashboard"
    edge: "left"
    panelWidth: 340

    SystemClock { id: clock; enabled: dashboard.visible; precision: SystemClock.Seconds }
    readonly property var english: Qt.locale("en_US")
    /// Months away from the current one.
    property int offset: 0
    onOpenChanged: if (open) { offset = 0; Ai.now = new Date(); Ai.refresh(); }

    readonly property MprisPlayer player: Mpris.players.values.find(player => player.isPlaying) ?? Mpris.players.values[0] ?? null
    function time(seconds) { return Math.floor(seconds / 60) + ":" + String(Math.floor(seconds % 60)).padStart(2, "0"); }

    Flickable {
        anchors.fill: parent
        contentHeight: column.implicitHeight
        boundsBehavior: Flickable.StopAtBounds
        ColumnLayout {
            id: column
            width: parent.width
            spacing: 10

            ColumnLayout {
                Layout.alignment: Qt.AlignHCenter
                spacing: 0
                Label { Layout.alignment: Qt.AlignHCenter; text: Qt.formatTime(clock.date, "HH:mm:ss"); color: Theme.accent; font.pixelSize: 40 }
                Label { Layout.alignment: Qt.AlignHCenter; text: dashboard.english.toString(clock.date, "dddd, d MMMM yyyy"); color: Theme.muted }
            }

            Card {
                id: calendar
                readonly property date month: new Date(clock.date.getFullYear(), clock.date.getMonth() + dashboard.offset, 1)
                RowLayout {
                    Layout.fillWidth: true
                    Box { text: "<"; onClicked: dashboard.offset-- }
                    Label {
                        Layout.fillWidth: true
                        horizontalAlignment: Text.AlignHCenter
                        text: dashboard.english.toString(calendar.month, "MMMM yyyy")
                        MouseArea { anchors.fill: parent; onClicked: dashboard.offset = 0 }
                    }
                    Box { text: ">"; onClicked: dashboard.offset++ }
                }
                Grid {
                    id: grid
                    Layout.fillWidth: true
                    columns: 7
                    readonly property real cell: width / 7
                    Repeater {
                        model: ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"]
                        Label { required property string modelData; width: grid.cell; height: 22; horizontalAlignment: Text.AlignHCenter; text: modelData; color: Theme.muted; font.pixelSize: 12 }
                    }
                    Repeater {
                        model: 42
                        Rectangle {
                            id: cell
                            required property int index
                            // Weeks start on Monday.
                            readonly property date day: new Date(calendar.month.getFullYear(), calendar.month.getMonth(), 1 + index - (calendar.month.getDay() + 6) % 7)
                            readonly property bool today: day.toDateString() === clock.date.toDateString()
                            width: grid.cell
                            height: 24
                            radius: Math.min(Theme.radius, height / 2)
                            color: today ? Theme.accent : "transparent"
                            Label {
                                anchors.centerIn: parent
                                text: cell.day.getDate()
                                color: cell.today ? Theme.background : cell.day.getMonth() !== calendar.month.getMonth() ? Theme.outline : cell.index % 7 > 4 ? Theme.accentDim : Theme.foreground
                            }
                        }
                    }
                }
            }

            Card {
                id: media
                title: dashboard.player ? dashboard.player.identity.toUpperCase() : "MEDIA"
                Label { visible: !dashboard.player; text: "Nothing is playing"; color: Theme.muted }
                RowLayout {
                    visible: !!dashboard.player
                    Layout.fillWidth: true
                    spacing: 10
                    ClippingRectangle {
                        visible: art.status === Image.Ready
                        implicitWidth: 56
                        implicitHeight: 56
                        radius: Math.min(Theme.radius, 8)
                        color: "transparent"
                        Image { id: art; anchors.fill: parent; asynchronous: true; sourceSize: Qt.size(112, 112); fillMode: Image.PreserveAspectCrop; source: dashboard.player?.trackArtUrl ?? "" }
                    }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2
                        Label { Layout.fillWidth: true; text: dashboard.player?.trackTitle || "Unknown title" }
                        Label { Layout.fillWidth: true; text: dashboard.player?.trackArtist ?? ""; color: Theme.muted; font.pixelSize: 12 }
                    }
                }
                Meter {
                    id: progress
                    readonly property real length: dashboard.player?.length ?? 0
                    visible: !!dashboard.player && dashboard.player.lengthSupported && length > 0
                    name: dashboard.time(dashboard.player?.position ?? 0)
                    text: dashboard.time(length)
                    value: length > 0 ? dashboard.player.position / length : 0
                    interactive: dashboard.player?.canSeek ?? false
                    onMoved: value => dashboard.player.position = value * length
                    // Players do not announce that time passes.
                    Timer { interval: 1000; repeat: true; running: dashboard.visible && (dashboard.player?.isPlaying ?? false); onTriggered: dashboard.player.positionChanged() }
                }
                RowLayout {
                    visible: !!dashboard.player
                    Layout.alignment: Qt.AlignHCenter
                    spacing: 6
                    Box { text: "|<"; button: dashboard.player?.canGoPrevious ?? false; opacity: button ? 1 : 0.4; onClicked: dashboard.player.previous() }
                    Box { text: dashboard.player?.isPlaying ? "PAUSE" : "PLAY"; on: dashboard.player?.isPlaying ?? false; implicitWidth: 64; onClicked: dashboard.player.togglePlaying() }
                    Box { text: ">|"; button: dashboard.player?.canGoNext ?? false; opacity: button ? 1 : 0.4; onClicked: dashboard.player.next() }
                }
            }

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

            Card {
                visible: Weather.city !== ""
                title: "WEATHER"
                Label { Layout.fillWidth: true; visible: !Weather.ready; text: Weather.error || "Loading…"; color: Weather.error ? Theme.alert : Theme.muted }
                Label { Layout.fillWidth: true; visible: Weather.ready; text: Weather.temperature + "°  " + Weather.sky + ", " + Weather.place; color: Theme.accent }
                Repeater {
                    model: Weather.days
                    RowLayout {
                        required property var modelData
                        Layout.fillWidth: true
                        Label { Layout.preferredWidth: 40; text: modelData.name; color: Theme.muted }
                        Label { Layout.fillWidth: true; text: modelData.sky }
                        Label { text: modelData.range }
                    }
                }
            }
        }
    }
}
