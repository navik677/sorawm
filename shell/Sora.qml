// State of the compositor, through `sora-cli` (override with SORA_CLI).
pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

Singleton {
    id: sora

    readonly property string cli: Quickshell.env("SORA_CLI") || "sora-cli"
    property int active: 0
    property int count: 1
    /// The screens from left to right: { name, workspace, focused, x, y, width, height, scale }
    property var outputs: []
    /// The one the pointer is on.
    readonly property var output: outputs.find(output => output.focused) ?? null
    /// The workspace on a screen.
    function workspaceOn(name) { return outputs.find(output => output.name === name)?.workspace ?? active; }
    property var occupied: []
    property string tiling: ""
    property string title: ""
    property string keyboard: ""
    property string keyboardName: ""
    property bool caps: false
    /// No effects, no sleep.
    property bool game: false
    /// `[idle]` is held back.
    property bool awake: false
    /// "off", "on" or "auto", and whether the night light is on now.
    property string nightMode: "off"
    property bool night: false
    /// `[appearance] theme_mode`: "light", "dark", "auto", or "none" without one.
    property string themeMode: "none"
    /// What it is now: "light" or "dark".
    property string scheme: "dark"

    function call(...args) { Quickshell.execDetached([cli].concat(args.map(String))); }

    function read(line) {
        let m;
        if ((m = line.match(/^tags active=(\d+) occupied=(\S*) layout=(\S+) count=(\d+)/))) {
            active = Number(m[1]);
            occupied = m[2] ? m[2].split(",").map(Number) : [];
            tiling = m[3];
            count = Number(m[4]);
        } else if (line.startsWith("outputs ")) {
            try { outputs = JSON.parse(line.slice(8)); } catch (error) { console.warn("outputs", error); }
        } else if ((m = line.match(/^activewindow (.*)$/))) {
            title = m[1] === "none" ? "" : m[1].replace(/ \d+x\d+$/, "");
        } else if ((m = line.match(/^keyboard layout=(\S+) index=\d+ caps=(on|off) name=(.*)$/))) {
            keyboardName = m[3];
            caps = m[2] === "on";
            keyboard = m[1];
        } else if ((m = line.match(/^theme mode=(\S+) scheme=(\S+)$/))) {
            themeMode = m[1];
            scheme = m[2];
        } else if ((m = line.match(/^awake (on|off)$/))) {
            awake = m[1] === "on";
        } else if ((m = line.match(/^gamemode (on|off)$/))) {
            game = m[1] === "on";
        } else if ((m = line.match(/^nightlight mode=(\S+) on=(\S+)/))) {
            nightMode = m[1];
            night = m[2] === "true";
        }
    }

    Process {
        id: events
        command: [sora.cli, "subscribe"]
        running: true
        stdout: SplitParser { onRead: line => sora.read(line) }
        onExited: reconnect.restart()
    }
    Timer { id: reconnect; interval: 1000; onTriggered: events.running = true }
}
