// Settings: key combinations. A click on one waits for the new keys.
import Quickshell.Wayland
import QtQuick
import QtQuick.Layouts

ColumnLayout {
    id: page
    required property var window
    spacing: 10
    /// Combination that waits for new keys.
    property string recording: ""
    function show(combination) { return combination.toUpperCase().split("+").join(" + "); }
    onVisibleChanged: recording = ""

    // sora must not act on the keys that are typed for a new combination.
    ShortcutInhibitor { window: page.window; enabled: page.recording !== "" }
    Item {
        id: listener
        focus: page.recording !== ""
        onFocusChanged: if (!focus) page.recording = ""
        Keys.onPressed: event => {
            event.accepted = true;
            if ([Qt.Key_Shift, Qt.Key_Control, Qt.Key_Alt, Qt.Key_AltGr, Qt.Key_Meta, Qt.Key_Super_L, Qt.Key_Super_R].includes(event.key) || event.isAutoRepeat) return;
            const old = page.recording;
            page.recording = "";
            if (event.key === Qt.Key_Escape) return;
            // Names as in config.toml, whatever layout is active.
            const name = Config.keys[event.nativeScanCode - 8];
            if (!name) { Config.problem = "This key cannot be used"; return; }
            const held = [[Qt.MetaModifier, "super"], [Qt.ControlModifier, "ctrl"], [Qt.AltModifier, "alt"], [Qt.ShiftModifier, "shift"]]
                .filter(([bit]) => event.modifiers & bit).map(([, word]) => word);
            Config.run("bind", old, held.concat(name).join("+"));
        }
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 8
        Field { id: filter; hint: "Search" }
        Box { visible: Config.binds.some(bind => bind.changed); implicitHeight: 28; text: "FORGET ALL CHANGES"; onClicked: Config.run("bind-reset") }
    }
    Label { Layout.fillWidth: true; text: "Click a combination, then press the new one. Esc leaves it as it is."; color: Theme.muted; font { pixelSize: 11; bold: false } }
    ColumnLayout {
        Layout.fillWidth: true
        spacing: 2
        Repeater {
            model: Config.binds.filter(bind => (bind.combination + " " + bind.does + " " + Config.explain(bind)).toLowerCase().includes(filter.text.trim().toLowerCase()))
                .sort((a, b) => b.changed - a.changed)
            Rectangle {
                id: row
                required property var modelData
                readonly property bool waits: page.recording === modelData.combination
                Layout.fillWidth: true
                implicitHeight: 28
                radius: Math.min(Theme.radius, 8)
                color: over.containsMouse || waits ? Theme.surface : "transparent"
                Behavior on color { Tint {} }
                Label { id: keys; anchors { left: parent.left; leftMargin: 8; verticalCenter: parent.verticalCenter } width: 240; text: row.waits ? "PRESS KEYS…" : page.show(row.modelData.combination); color: row.waits ? Theme.alert : Theme.accent }
                Label { anchors { left: keys.right; leftMargin: 12; right: mark.left; rightMargin: 8; verticalCenter: parent.verticalCenter } text: Config.explain(row.modelData); maximumLineCount: 1; font.bold: false }
                Label { id: mark; anchors { right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter } text: row.modelData.changed ? "changed" : ""; color: Theme.muted; font { pixelSize: 11; bold: false } }
                MouseArea { id: over; anchors.fill: parent; hoverEnabled: true; onClicked: { page.recording = row.modelData.combination; listener.forceActiveFocus(); } }
            }
        }
    }
}
