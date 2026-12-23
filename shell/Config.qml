// Reads and changes settings, through `sora-config` (override with SORA_CONFIG).
// It writes overrides.toml; everybody who watches that file follows.
pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

Singleton {
    id: config

    readonly property string program: Quickshell.env("SORA_CONFIG") || "sora-config"
    /// Somebody looks at `values`, `binds` and so on.
    property bool watched: false
    onWatchedChanged: if (watched) { problem = ""; refresh(); }

    /// All settings together, and those from overrides.toml alone.
    property var values: ({})
    property var overrides: ({})
    /// { combination, does, action, changed }
    property var binds: []
    /// What it does, in words.
    readonly property var words: ({
        close: "Close the window", togglefloating: "Float or tile", togglepin: "On all workspaces", zoomin: "Magnify", zoomout: "Magnify less", focusoutput: "Next screen", movetooutput: "Window to the next screen", togglefullscreen: "Full screen",
        toggleminimized: "Minimise", togglemaximized: "Maximise", togglepseudo: "Own size in the tile", togglesplit: "Turn the split",
        layoutnext: "Next layout", exit: "Log out", lock: "Lock", overview: "Overview", switchernext: "Switch window", switcherprev: "Switch window, back",
        focusprev: "Previous window", focusnext: "Next window", swapprev: "Swap with the previous", swapnext: "Swap with the next",
        focusleft: "Window to the left", focusright: "Window to the right", focusup: "Window above", focusdown: "Window below",
        swapleft: "Swap left", swapright: "Swap right", swapup: "Swap up", swapdown: "Swap down", resize: "Resize",
        workspacenext: "Next workspace", workspaceprev: "Previous workspace", togglespecial: "Special workspace", movetospecial: "To the special workspace"
    })
    function explain(bind) {
        const place = bind.does.match(/^(moveto)?workspace (\d+)$/);
        if (place) return (place[1] ? "Window to workspace " : "Workspace ") + (Number(place[2]) + 1);
        return words[bind.does] ?? bind.does;
    }
    /// Key code -> name.
    property var keys: ({})
    property var presets: []
    /// The display: { name, size, scale, refresh, rates }
    property var output: ({ name: "", size: "", scale: 1, refresh: 60, rates: [] })
    /// The display to set up when there are several; "" is the one with the pointer.
    property string display: ""
    onDisplayChanged: refresh()
    property string wallpaper: ""
    /// What went wrong last.
    property string problem: ""

    function look(from, key) {
        const parts = key.split(".");
        if (parts[0] === "monitor") {
            const monitors = [].concat(from.monitor ?? []), named = name => monitors.find(monitor => (monitor.name || "*") === name);
            return (named(parts[1]) ?? named("*"))?.[parts[2]];
        }
        return parts.reduce((table, part) => table?.[part], from);
    }
    function value(key, fallback) { return look(values, key) ?? fallback; }
    function changed(key) { return look(overrides, key) !== undefined; }

    /// Changes nobody has written yet: a slider is faster than a process.
    property var waiting: ({})
    property var commands: []

    function set(key, value) {
        // JSON is written like TOML here.
        waiting[key] = JSON.stringify(value);
        next();
    }
    function toggle(key, fallback) { set(key, !value(key, fallback)); }
    /// Back to config.toml.
    function unset(...keys) {
        for (const key of keys) delete waiting[key];
        run("unset", ...keys);
    }
    /// Any other command of sora-config.
    function run(...args) { commands.push(args); next(); }
    function toggleTheme() { set("appearance.theme_mode", Sora.scheme === "dark" ? "light" : "dark"); }

    function next() {
        if (writer.running) return;
        const names = Object.keys(waiting);
        if (names.length) {
            writer.command = names.reduce((all, name) => all.concat(name, waiting[name]), [program, "set"]);
            waiting = {};
        } else if (commands.length) writer.command = [program].concat(commands.shift());
        else return;
        writer.running = true;
    }
    Process {
        id: writer
        stderr: StdioCollector { id: errors }
        onExited: code => {
            config.problem = code ? errors.text.trim() || "sora-config failed" : "";
            if (code) console.warn("sora-config:", config.problem);
            else if (config.watched) check.running = true;
            config.next();
            later.restart();
        }
    }
    // sora has seen the file already; this tells whether it could use it.
    Process {
        id: check
        command: [Sora.cli, "reload"]
        stdout: StdioCollector { onStreamFinished: if (text.startsWith("error")) config.problem = text.trim() }
    }

    function refresh() { if (watched) for (const process of [dump, list, about, picture]) process.running = true; }
    Timer { id: later; interval: 60; onTriggered: config.refresh() }
    // Also after changes from elsewhere, config.toml included.
    Connections { target: Theme; enabled: config.watched; function onSettingsChanged() { later.restart(); } }

    function json(text, use) {
        try { use(JSON.parse(text)); } catch (error) { config.problem = String(error); }
    }
    Process {
        id: dump
        command: [config.program, "dump"]
        stdout: StdioCollector {
            onStreamFinished: config.json(text, all => {
                config.values = all.config;
                config.overrides = all.overrides;
                config.binds = all.binds;
                config.keys = all.keys;
                if (all.problem) config.problem = all.problem;
            })
        }
    }
    Process {
        id: list
        command: [config.program, "preset", "list", "--json"]
        stdout: StdioCollector { onStreamFinished: config.json(text, all => config.presets = all) }
    }
    Process {
        id: about
        command: [Sora.cli, "output"].concat(config.display || [])
        stdout: StdioCollector {
            onStreamFinished: {
                const found = text.match(/^output name=(.*) size=(\S+) scale=(\S+) refresh=(\S+) rates=(\S*)/);
                if (found) config.output = { name: found[1], size: found[2], scale: Number(found[3]), refresh: Number(found[4]), rates: found[5].split(",").filter(rate => rate).map(Number) };
            }
        }
    }
    Process {
        id: picture
        command: ["sora-wallpaper", "current"]
        stdout: StdioCollector { onStreamFinished: config.wallpaper = text.trim() }
    }
}
