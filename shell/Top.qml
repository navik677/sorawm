// The top panel: time and weather, calendar, media and lyrics.
import Quickshell
import Quickshell.Services.Mpris
import Quickshell.Widgets
import QtQuick
import QtQuick.Layouts

Drawer {
    id: panel
    name: "top"
    edge: "top"
    panelWidth: Agenda.wanted ? 1100 : 860
    panelHeight: columns.implicitHeight + 28 + (Lyrics.lines.length ? karaoke.implicitHeight + 10 : 0)

    Binding { target: Panels; property: "top"; value: panel.open ? Qt.size(panel.panelWidth, panel.panelHeight + panel.gap) : Qt.size(0, 0) }
    SystemClock { id: clock; enabled: panel.visible; precision: SystemClock.Seconds }
    readonly property var english: Qt.locale("en_US")
    /// Months away from the current one.
    property int offset: 0
    onOpenChanged: if (open) { offset = 0; chosen = clock.date; }
    /// The day whose appointments are shown.
    property date chosen: new Date()
    Binding { target: Agenda; property: "active"; value: panel.open }
    Binding { target: Agenda; property: "month"; value: calendar.month }

    readonly property MprisPlayer player: Media.player
    Binding { target: Lyrics; property: "active"; value: panel.open }
    function time(seconds) { return Math.floor(seconds / 60) + ":" + String(Math.floor(seconds % 60)).padStart(2, "0"); }

    RowLayout {
        id: columns
        width: parent.width
        spacing: 10

        ColumnLayout {
            Layout.preferredWidth: 250
            Layout.maximumWidth: 250
            Layout.fillHeight: true
            spacing: 10
            ColumnLayout {
                Layout.alignment: Qt.AlignCenter
                Layout.fillHeight: false
                spacing: 0
                Label { Layout.alignment: Qt.AlignHCenter; text: Qt.formatTime(clock.date, "HH:mm:ss"); color: Theme.accent; font.pixelSize: 44 }
                Label { Layout.alignment: Qt.AlignHCenter; text: panel.english.toString(clock.date, "dddd"); color: Theme.foreground }
                Label { Layout.alignment: Qt.AlignHCenter; text: panel.english.toString(clock.date, "d MMMM yyyy"); color: Theme.muted }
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
                        Label { Layout.preferredWidth: 32; text: modelData.name; color: Theme.muted }
                        Label { Layout.fillWidth: true; text: modelData.sky }
                        Label { text: modelData.range }
                    }
                }
            }
        }

        Card {
            id: calendar
            Layout.preferredWidth: 290
            Layout.fillHeight: true
            readonly property date month: new Date(clock.date.getFullYear(), clock.date.getMonth() + panel.offset, 1)
            RowLayout {
                Layout.fillWidth: true
                Box { text: "<"; onClicked: panel.offset-- }
                Label {
                    Layout.fillWidth: true
                    horizontalAlignment: Text.AlignHCenter
                    text: panel.english.toString(calendar.month, "MMMM yyyy")
                    MouseArea { anchors.fill: parent; onClicked: panel.offset = 0 }
                }
                Box { text: ">"; onClicked: panel.offset++ }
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
                        border { width: Agenda.wanted && day.toDateString() === panel.chosen.toDateString() ? 1 : 0; color: Theme.accent }
                        Rectangle { visible: Agenda.of(cell.day).length > 0; anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 1 } width: 4; height: 2; color: cell.today ? Theme.background : Theme.accent }
                        MouseArea { anchors.fill: parent; enabled: Agenda.wanted; onClicked: panel.chosen = cell.day }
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
            visible: Agenda.wanted
            Layout.preferredWidth: 230
            Layout.fillHeight: true
            title: panel.english.toString(panel.chosen, "ddd d MMMM").toUpperCase()
            readonly property var list: Agenda.of(panel.chosen)
            Label { visible: !parent.parent.list.length; text: Agenda.problem || "Nothing planned"; color: Agenda.problem ? Theme.alert : Theme.muted; Layout.fillWidth: true; wrapMode: Text.Wrap; font.bold: false }
            ListView {
                visible: count > 0
                Layout.fillWidth: true
                implicitHeight: 170
                clip: true
                spacing: 6
                boundsBehavior: Flickable.StopAtBounds
                model: parent.parent.list
                delegate: Item {
                    id: event
                    required property var modelData
                    width: ListView.view.width
                    height: lines.implicitHeight
                    Rectangle { width: 2; height: parent.height; color: event.modelData.whole ? Theme.accentDim : Theme.accent }
                    Column {
                        id: lines
                        x: 10
                        width: parent.width - 10
                        Label { width: parent.width; text: event.modelData.title; elide: Text.ElideRight; maximumLineCount: 1 }
                        Label { width: parent.width; visible: text !== ""; text: [event.modelData.time || "All day", event.modelData.place.split("\n")[0]].filter(part => part).join("  "); color: Theme.muted; elide: Text.ElideRight; font { pixelSize: 12; bold: false } }
                    }
                }
            }
        }

        Card {
            Layout.preferredWidth: 270
            Layout.fillHeight: true
            title: panel.player ? panel.player.identity.toUpperCase() : "MEDIA"
            Label { visible: !panel.player; text: "Nothing is playing"; color: Theme.muted }
            Flow {
                visible: Media.players.length > 1
                Layout.fillWidth: true
                spacing: 4
                Repeater {
                    model: ScriptModel { values: Media.players }
                    Box {
                        required property var modelData
                        text: modelData.identity || "Player"
                        maximumWidth: 118
                        on: modelData === Media.player
                        // The one that plays on its own stays the one that is shown.
                        tint: modelData.dbusName === Media.chosen ? Theme.accent : Theme.accentDim
                        onClicked: Media.choose(modelData)
                    }
                }
            }
            ClippingRectangle {
                visible: art.status === Image.Ready
                Layout.alignment: Qt.AlignHCenter
                implicitWidth: 84
                implicitHeight: 84
                radius: Math.min(Theme.radius, 8)
                color: "transparent"
                Image { id: art; anchors.fill: parent; asynchronous: true; sourceSize: Qt.size(168, 168); fillMode: Image.PreserveAspectCrop; source: panel.player?.trackArtUrl ?? "" }
            }
            ColumnLayout {
                visible: !!panel.player
                Layout.fillWidth: true
                spacing: 2
                Label { Layout.fillWidth: true; horizontalAlignment: Text.AlignHCenter; text: panel.player?.trackTitle || "Unknown title" }
                Label { Layout.fillWidth: true; horizontalAlignment: Text.AlignHCenter; text: panel.player?.trackArtist ?? ""; color: Theme.muted; font.pixelSize: 12 }
            }
            Meter {
                readonly property real length: panel.player?.length ?? 0
                visible: !!panel.player && panel.player.lengthSupported && length > 0
                name: panel.time(panel.player?.position ?? 0)
                text: panel.time(length)
                value: length > 0 ? panel.player.position / length : 0
                interactive: panel.player?.canSeek ?? false
                onMoved: value => panel.player.position = value * length
                // Players do not announce that time passes.
                Timer { interval: 1000; repeat: true; running: panel.visible && (panel.player?.isPlaying ?? false); onTriggered: panel.player.positionChanged() }
            }
            Box { visible: Songs.possible; Layout.alignment: Qt.AlignHCenter; text: Songs.listening ? "LISTENING…" : "WHAT SONG IS THIS?"; on: Songs.listening; flat: true; tint: Theme.accentDim; onClicked: Songs.listen() }
            Bars { visible: possible && !!panel.player; Layout.fillWidth: true; Layout.preferredHeight: 28; active: panel.open && (panel.player?.isPlaying ?? false) }
            RowLayout {
                visible: !!panel.player
                Layout.alignment: Qt.AlignHCenter
                spacing: 6
                Box { text: "|<"; button: panel.player?.canGoPrevious ?? false; opacity: button ? 1 : 0.4; onClicked: panel.player.previous() }
                Box { text: panel.player?.isPlaying ? "PAUSE" : "PLAY"; on: panel.player?.isPlaying ?? false; implicitWidth: 64; onClicked: panel.player.togglePlaying() }
                Box { text: ">|"; button: panel.player?.canGoNext ?? false; opacity: button ? 1 : 0.4; onClicked: panel.player.next() }
            }
        }
    }
    Card {
        id: karaoke
        anchors { left: parent.left; right: parent.right; top: columns.bottom; topMargin: 10 }
        opacity: Lyrics.lines.length ? 1 : 0
        visible: opacity > 0
        Behavior on opacity { NumberAnimation { duration: Motion.leave } }
        Karaoke { Layout.fillWidth: true }
    }
}
