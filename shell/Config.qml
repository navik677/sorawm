// Changes settings, through `sora-config` (override with SORA_CONFIG). It writes
// overrides.toml; everybody who watches that file follows.
pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

Singleton {
    id: config

    readonly property string program: Quickshell.env("SORA_CONFIG") || "sora-config"
    /// Changes nobody has written yet: a slider is faster than a process.
    property var waiting: ({})

    function set(key, value) {
        // JSON is written like TOML here.
        waiting[key] = JSON.stringify(value);
        write();
    }
    function write() {
        const keys = Object.keys(waiting);
        if (writer.running || keys.length === 0) return;
        writer.command = keys.reduce((all, key) => all.concat(key, waiting[key]), [program, "set"]);
        waiting = {};
        writer.running = true;
    }
    function toggleTheme() { set("appearance.theme_mode", Sora.scheme === "dark" ? "light" : "dark"); }

    Process {
        id: writer
        stderr: StdioCollector { onStreamFinished: if (text) console.warn("sora-config:", text.trim()) }
        onExited: config.write()
    }
}
