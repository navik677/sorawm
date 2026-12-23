// Icons of the pinned and the running programs: a click starts one or goes to its
// windows in turn, the middle button starts another, the right one pins it.
import Quickshell
import Quickshell.Wayland
import Quickshell.Widgets
import QtQuick

Grid {
    id: tasks
    property int size: 40
    property bool vertical: false
    readonly property int count: entries.length
    columns: vertical ? 1 : 99
    spacing: Math.max(2, Math.round(size / 10))

    function entryOf(id) { return DesktopEntries.byId(id) ?? DesktopEntries.heuristicLookup(id); }
    /// { id, entry, windows, pinned }
    readonly property var entries: {
        const list = Look.pinned.map(id => ({ id: id, entry: tasks.entryOf(id), windows: [], pinned: true })).filter(item => item.entry);
        for (const window of ToplevelManager.toplevels.values) {
            const entry = tasks.entryOf(window.appId), id = entry?.id ?? window.appId;
            let item = list.find(item => (item.entry?.id ?? item.id) === id);
            if (!item) list.push(item = { id: id, entry: entry, windows: [], pinned: false });
            item.windows.push(window);
        }
        return list;
    }
    function use(item, button) {
        if (button === Qt.RightButton) {
            if (!item.entry) return;
            const rest = Look.pinned.filter(id => tasks.entryOf(id)?.id !== item.entry.id);
            Config.set("shell.dock.pinned", (item.pinned ? rest : rest.concat(item.entry.id)).join(" "));
        } else if (button === Qt.MiddleButton || !item.windows.length) item.entry?.execute();
        else {
            const at = item.windows.findIndex(window => window.activated);
            item.windows[(at + 1) % item.windows.length].activate();
        }
    }

    move: Transition { NumberAnimation { properties: "x,y"; duration: Motion.leave; easing.type: Easing.OutCubic } }
    add: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Motion.quick } }
    Repeater {
        model: ScriptModel { values: tasks.entries; objectProp: "id" }
        Rectangle {
            id: task
            required property var modelData
            readonly property bool active: modelData.windows.some(window => window.activated)
            width: tasks.size
            height: tasks.size
            radius: Math.min(Theme.radius, height / 4)
            color: area.containsMouse || active ? Theme.surface : "transparent"
            Behavior on color { Tint {} }
            IconImage {
                anchors.centerIn: parent
                anchors.verticalCenterOffset: -1
                implicitSize: Math.round(tasks.size * 0.68)
                source: Quickshell.iconPath(task.modelData.entry?.icon ?? task.modelData.id, "application-x-executable")
                opacity: task.modelData.windows.length ? 1 : 0.7
            }
            // One mark for each window, up to three.
            Row {
                anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom }
                spacing: 2
                Repeater {
                    model: Math.min(3, task.modelData.windows.length)
                    Rectangle { width: task.active ? 8 : 4; height: 2; color: task.active ? Theme.accent : Theme.muted; Behavior on width { NumberAnimation { duration: Motion.quick } } }
                }
            }
            MouseArea { id: area; anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton; onClicked: mouse => tasks.use(task.modelData, mouse.button) }
        }
    }
}
