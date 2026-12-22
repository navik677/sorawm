// A slider for a number in the configuration.
import QtQuick
import QtQuick.Layouts

RowLayout {
    id: slide
    /// Without one `value` is given and `moved` tells what was chosen.
    property string key: ""
    signal moved(real number)
    property real from: 0
    property real to: 100
    property real step: 1
    property real fallback: 0
    property string unit: ""
    readonly property int digits: step < 0.01 ? 3 : step < 0.1 ? 2 : step < 1 ? 1 : 0
    property real value: key ? Number(Config.value(key, fallback)) : fallback
    /// What was chosen here, until the configuration says it too.
    property real chosen: NaN
    readonly property real shown: Number.isNaN(chosen) ? value : chosen
    // Later: `shown` is being worked out right now.
    onValueChanged: Qt.callLater(() => { if (!area.pressed) chosen = NaN; })

    function choose(number) {
        const next = Number((Math.round(Math.max(from, Math.min(to, number)) / step) * step).toFixed(digits));
        if (next === shown) return;
        chosen = next;
        if (key) Config.set(key, next);
        moved(next);
    }

    Layout.fillWidth: true
    spacing: 10
    Rectangle {
        id: track
        Layout.fillWidth: true
        implicitHeight: 12
        radius: Math.min(Theme.radius, height / 2)
        color: Theme.surface
        Rectangle {
            width: parent.width * Math.max(0, Math.min(1, (slide.shown - slide.from) / (slide.to - slide.from)))
            height: parent.height
            radius: parent.radius
            color: Theme.accent
            Behavior on width { enabled: !area.pressed; NumberAnimation { duration: Motion.quick; easing.type: Easing.OutCubic } }
        }
        MouseArea {
            id: area
            anchors { fill: parent; margins: -8 }
            preventStealing: true
            function move(x) { slide.choose(slide.from + (x - 8) / track.width * (slide.to - slide.from)); }
            onPressed: mouse => move(mouse.x)
            onPositionChanged: mouse => { if (pressed) move(mouse.x); }
            onReleased: settle.restart()
            // No wheel: it scrolls the page, and would change what it passes over.
        }
    }
    // When it could not be written the old value comes back.
    Timer { id: settle; interval: 1500; onTriggered: if (!area.pressed) slide.chosen = NaN }
    Label { Layout.preferredWidth: 58; horizontalAlignment: Text.AlignRight; text: slide.shown.toFixed(slide.digits) + slide.unit }
}
