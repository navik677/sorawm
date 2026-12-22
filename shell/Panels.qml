// Which panel is open. One at a time.
pragma Singleton
import Quickshell
import QtQuick

Singleton {
    id: panels

    readonly property var names: ["launcher", "dashboard", "sidebar", "top", "session"]
    property string current: ""
    /// Opened on purpose: stays until it is closed. A panel opened by touching
    /// the edge closes when the pointer leaves it.
    property bool pinned: false
    /// What the launcher starts with.
    property string query: ""
    /// The settings window is open; it is a window and no panel.
    property bool settings: false
    /// How far the open top panel reaches down, and its width.
    property size top: Qt.size(0, 0)

    /// Prefixes that make the launcher something else.
    readonly property var modes: ({ clipboard: ";", emoji: ":", commands: ">", calculator: "=" })

    function open(name) {
        const mode = modes[name];
        if (mode === undefined && !names.includes(name)) return false;
        query = mode ?? "";
        pinned = true;
        current = mode === undefined ? name : "launcher";
        return true;
    }
    function toggle(name) {
        const mode = modes[name];
        const same = current === (mode === undefined ? name : "launcher") && query === (mode ?? "");
        // One that was only peeked at becomes a permanent one.
        if (same && pinned) { close(); return true; }
        return open(name);
    }
    function peek(name) {
        if (current !== "") return;
        pinned = false;
        current = name;
    }
    function close() { current = ""; }
}
