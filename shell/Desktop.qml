// Clock, date and weather on the wallpaper, below all windows.
import Quickshell
import Quickshell.Wayland
import QtQuick

PanelWindow {
    id: desktop
    readonly property string place: Look.desktop
    readonly property bool low: place.startsWith("bottom")
    readonly property bool middle: place === "center"
    readonly property int side: place.endsWith("left") ? Text.AlignLeft : place.endsWith("right") ? Text.AlignRight : Text.AlignHCenter

    visible: place !== "none"
    anchors { top: !middle && !low; bottom: low; left: side === Text.AlignLeft; right: side === Text.AlignRight }
    margins { top: 48; bottom: 48; left: 56; right: 56 }
    implicitWidth: column.width + 48
    implicitHeight: column.height + 32
    exclusionMode: ExclusionMode.Normal
    exclusiveZone: 0
    color: "transparent"
    // The pointer goes to what is below.
    mask: Region {}
    WlrLayershell.layer: WlrLayer.Bottom
    WlrLayershell.namespace: "sora-shell-desktop"
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.None

    SystemClock { id: clock; enabled: desktop.visible; precision: SystemClock.Minutes }
    component Line: Label { width: column.width; horizontalAlignment: desktop.side; elide: Text.ElideNone }
    // Readable on every picture.
    Rectangle { anchors.fill: parent; radius: Theme.radius; color: Qt.alpha(Theme.background, 0.55) }
    Column {
        id: column
        anchors.centerIn: parent
        width: Math.max(time.implicitWidth, date.implicitWidth, weather.visible ? weather.implicitWidth : 0)
        spacing: 2
        Line { id: time; text: Qt.formatTime(clock.date, "HH:mm"); color: Theme.accent; font.pixelSize: 96 }
        Line { id: date; text: Qt.locale("en_US").toString(clock.date, "dddd, d MMMM"); font.pixelSize: 22 }
        Line { id: weather; visible: Weather.city !== "" && Weather.ready; text: Weather.temperature + "°  " + Weather.sky; font { pixelSize: 16; bold: false } }
    }
}
