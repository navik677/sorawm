// sora-shell: bar, launcher, top panel, sidebars, notifications, OSD and session menu.
// Start it with `sora-shell`; `sora-shell toggle launcher` talks to it.
import Quickshell
import Quickshell.Io
import QtQuick

ShellRoot {
    // On every screen. The panels open on the one the pointer is on.
    Variants {
        model: Quickshell.screens
        Scope {
            id: each
            required property var modelData
            Bar { screen: each.modelData }
            Dock { screen: each.modelData }
            Desktop { screen: each.modelData }
            Edge { screen: each.modelData; opens: "dashboard" }
            Edge { screen: each.modelData; opens: "sidebar"; edge: "right" }
            Edge { screen: each.modelData; opens: "top"; edge: "top" }
        }
    }
    Dashboard {}
    Sidebar {}
    Top {}
    ChatPanel {}
    DeskPanel {}
    Launcher {}
    Session {}
    Share { id: share }
    Keyboard {}
    Popups {}
    Osd {}
    Polkit {}
    Snip {}
    // Another wallpaper from the folder now and then.
    Timer {
        readonly property int minutes: Math.max(0, Theme.number("wallpaper", "change_every", 0))
        interval: Math.min(minutes, 10080) * 60000
        repeat: true
        running: minutes > 0 && !Sora.game
        onTriggered: Quickshell.execDetached(["sora-wallpaper", "random"])
    }
    LazyLoader { active: Panels.settings; Settings {} }

    IpcHandler {
        target: "shell"
        function toggle(panel: string): string {
            if (panel === "settings") {
                Panels.settings = !Panels.settings;
                return "ok";
            }
            if (panel === "theme") {
                Config.toggleTheme();
                return "ok";
            }
            return Panels.toggle(panel) ? "ok" : "error: no such panel";
        }
        function close(): string { Panels.close(); return "ok"; }
        function quiet(): string {
            Notifications.silent = !Notifications.silent;
            return Notifications.silent ? "on" : "off";
        }
        function clear(): string { Notifications.clear(); return "ok"; }
        function snip(what: string): string { return Shots.begin(what) ? "ok" : "error: " + (Shots.problem || "no such action"); }
        function keyboard(): string { return Osk.toggle() ? "ok" : "error: needs wvkbd"; }
        function player(): string { return Media.next() || "error: no player"; }
        function dock(): string {
            Panels.dock = !Panels.dock && Look.dock !== "never";
            return Look.dock === "never" ? "error: no dock; see [shell.dock] show" : Panels.dock ? "on" : "off";
        }
        function share(answer: string, choices: string): string { share.ask(answer, choices); return "ok"; }
        function bar(): string { Panels.barFlipped = !Panels.barFlipped; return Panels.bar ? "on" : "off"; }
        function record(): string { Recorder.toggle(); return "ok"; }
    }
}
