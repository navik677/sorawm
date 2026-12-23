// How the bar and the popups look: `[shell.bar]` and `[shell]` of the configuration.
pragma Singleton
import Quickshell
import QtQuick

Singleton {
    id: look
    function text(key, fallback) { return Theme.settings[key] ?? fallback; }
    function one(key, allowed, fallback) {
        const value = text(key, fallback);
        return allowed.includes(value) ? value : fallback;
    }
    function whole(key, low, high, fallback) { return Math.round(Math.max(low, Math.min(high, Theme.number("shell.bar", key, fallback)))); }

    readonly property var positions: ["top", "bottom", "left", "right"]
    readonly property var styles: ["boxes", "plain", "solid", "islands"]
    readonly property var labelings: ["text", "icons", "values"]
    readonly property var workspaceStyles: ["numbers", "dots", "roman", "kanji"]
    readonly property var corners: ["top-left", "top-right", "bottom-left", "bottom-right"]

    readonly property bool bar: text("shell.bar.enabled", "true") !== "false"
    readonly property string position: one("shell.bar.position", positions, "bottom")
    readonly property bool vertical: position === "left" || position === "right"
    readonly property string style: one("shell.bar.style", styles, "boxes")
    /// "text": CPU 5%, "icons": a symbol instead of the word, "values": 5%.
    readonly property string labels: one("shell.bar.labels", labelings, "text")
    readonly property int fontSize: whole("font_size", 9, 22, 13)
    /// Height, or width of a bar at the side, where a word must fit in.
    readonly property int size: Math.max(whole("size", 20, 72, 28), vertical ? fontSize * 3 + 8 : fontSize + 8)
    readonly property int margin: whole("margin", 0, 48, 0)
    readonly property int spacing: whole("spacing", 0, 32, 4)
    readonly property real opacity: Math.max(0, Math.min(1, Theme.number("shell.bar", "opacity", 0.94)))
    readonly property string clock: text("shell.bar.clock", "HH:mm")
    readonly property string date: text("shell.bar.date", "ddd dd MMM")
    readonly property string workspaces: one("shell.bar.workspaces", workspaceStyles, "numbers")
    /// So many workspaces are always there, also empty ones.
    readonly property int always: whole("workspaces_shown", 0, 9, 0)

    /// What the bar can show, with names for the settings.
    readonly property var modules: Object.assign(Custom.names.reduce((all, name) => { all[name] = name + " (own)"; return all; }, {}), {
        launcher: "Launcher", workspaces: "Workspaces", title: "Window title", media: "Music", date: "Date", clock: "Clock",
        weather: "Weather", tray: "Tray", recorder: "Recording", timer: "Timer", privacy: "Microphone, camera, screen in use", tasks: "Programs", awake: "Stay awake", night: "Night light", keyboard: "Keyboard", profile: "Power profile", ai: "AI",
        cpu: "Processor", memory: "Memory", battery: "Battery", brightness: "Brightness", volume: "Volume",
        network: "Network", messages: "Messages", theme: "Light / dark", settings: "Settings", power: "Power"
    })
    readonly property var groups: ["left", "middle", "right"]
    readonly property var usual: ({
        left: "workspaces title",
        middle: "date clock",
        right: "tray recorder timer privacy awake night keyboard profile ai cpu memory battery brightness volume network messages power"
    })
    /// Group -> names. A name counts once, where it comes first.
    readonly property var order: {
        const seen = [], found = {};
        for (const group of groups)
            found[group] = text("shell.bar." + group, usual[group]).split(/[\s,]+/).filter(name => {
                if (!(name in modules) || seen.includes(name)) return false;
                seen.push(name);
                return true;
            });
        return found;
    }

    /// "never", "auto" (comes when the pointer is at the edge) or "always".
    readonly property var docks: ["never", "auto", "always"]
    readonly property string dock: one("shell.dock.show", docks, "never")
    readonly property int dockSize: Math.round(Math.max(24, Math.min(96, Theme.number("shell.dock", "size", 40))))
    /// Desktop ids of programs that are always there.
    readonly property var pinned: text("shell.dock.pinned", "").split(/[\s,]+/).filter((id, at, all) => id && all.indexOf(id) === at)

    /// The clock on the wallpaper.
    readonly property var desktops: ["none", "center"].concat(corners)
    readonly property string desktop: one("shell.desktop_clock", desktops, "none")
    readonly property string notifications: one("shell.notifications", corners, "top-right")
    readonly property string osd: one("shell.osd", ["top", "bottom"], "bottom")
    readonly property string launcher: one("shell.launcher", ["top", "center", "bottom"], "bottom")
}
