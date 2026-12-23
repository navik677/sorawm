// sora-shell: bar, launcher, top panel, sidebars, notifications, OSD and session menu.
// Start it with `sora-shell`; `sora-shell toggle launcher` talks to it.
import Quickshell
import Quickshell.Io

ShellRoot {
    Bar {}
    Edge { opens: "dashboard" }
    Edge { opens: "sidebar"; edge: "right" }
    Edge { opens: "top"; edge: "top" }
    Dashboard {}
    Sidebar {}
    Top {}
    Launcher {}
    Session {}
    Popups {}
    Osd {}
    Polkit {}
    Snip {}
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
        function player(): string { return Media.next() || "error: no player"; }
        function bar(): string { Panels.barFlipped = !Panels.barFlipped; return Panels.bar ? "on" : "off"; }
        function record(): string { Recorder.toggle(); return "ok"; }
    }
}
