// Modules of the bar that the user makes: `[shell.module.NAME]` with `command`, and
// `interval` in seconds. Without an interval the command keeps running and every line
// it writes is the new text. Not under `[shell.bar]`: presets may change that, and a
// preset must never bring a command.
pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

Singleton {
    id: custom
    readonly property var names: {
        const found = [];
        for (const key in Theme.settings) {
            const name = key.match(/^shell\.module\.([\w-]+)\.command$/);
            if (name) found.push(name[1]);
        }
        return found.sort();
    }
    function option(name, key) { return Theme.settings["shell.module." + name + "." + key] ?? ""; }
    /// Name -> the last line.
    property var texts: ({})
    function say(name, text) { texts = Object.assign({}, texts, { [name]: text.trim().slice(0, 200) }); }
    function click(name) { const command = option(name, "click"); if (command) Quickshell.execDetached(["sh", "-c", command]); }

    Instantiator {
        // Only what is on the bar runs.
        model: ScriptModel { values: custom.names.filter(name => Look.groups.some(group => Look.order[group].includes(name))) }
        QtObject {
            id: one
            required property string modelData
            readonly property string command: custom.option(modelData, "command")
            readonly property real interval: Math.max(0, Number(custom.option(modelData, "interval")) || 0)
            property string last: ""
            readonly property Process process: Process {
                command: ["sh", "-c", one.command]
                running: true
                stdout: SplitParser { onRead: line => { if (one.interval) one.last = line; else custom.say(one.modelData, line); } }
                onExited: {
                    if (one.interval) custom.say(one.modelData, one.last);
                    one.last = "";
                    // One that ends too early must not be started all the time.
                    again.interval = (one.interval ? Math.max(1, one.interval) : 10) * 1000;
                    again.restart();
                }
            }
            readonly property Timer timer: Timer { id: again; onTriggered: one.process.running = true }
        }
    }
}
