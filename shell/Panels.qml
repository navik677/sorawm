// Which panel is open. One at a time.
pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

Singleton {
    id: panels

    readonly property var names: ["launcher", "dashboard", "sidebar", "top", "session", "keys", "chat", "desk"]
    property string current: ""
    /// Opened on purpose: stays until it is closed. A panel opened by touching
    /// the edge closes when the pointer leaves it.
    property bool pinned: false
    /// The bar by key: the other way round than the settings say.
    property bool barFlipped: false
    readonly property bool bar: Look.bar !== barFlipped
    /// The hidden dock, called by key.
    property bool dock: false
    /// What the launcher starts with.
    property string query: ""
    /// The settings window is open; it is a window and no panel.
    property bool settings: false
    /// The settings start with the page for new users.
    property bool welcome: false
    onSettingsChanged: if (!settings) welcome = false

    // sora-session leaves this file when it made the first configuration.
    readonly property string firstRun: (Quickshell.env("XDG_STATE_HOME") || Quickshell.env("HOME") + "/.local/state") + "/sora/first-run"
    FileView {
        path: panels.firstRun
        printErrors: false
        onLoaded: {
            Quickshell.execDetached(["rm", "-f", panels.firstRun]);
            panels.welcome = true;
            panels.settings = true;
        }
    }
    /// How far the open top panel reaches down, and its width.
    property size top: Qt.size(0, 0)

    /// Prefixes that make the launcher something else.
    readonly property var modes: ({ clipboard: ";", emoji: ":", commands: ">", calculator: "=", web: "?", translate: "@" })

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
