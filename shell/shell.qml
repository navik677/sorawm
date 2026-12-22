// sora-shell: bar, launcher, sidebars, notifications, OSD and session menu.
// Start it with `sora-shell`; `sora-shell toggle launcher` talks to it.
import Quickshell
import Quickshell.Io

ShellRoot {
    Bar {}
    Edge { opens: "dashboard" }
    Edge { opens: "sidebar"; right: true }
    Dashboard {}
    Sidebar {}
    Launcher {}
    Session {}
    Popups {}
    Osd {}

    IpcHandler {
        target: "shell"
        function toggle(panel: string): string {
            return Panels.toggle(panel) ? "ok" : "error: no such panel";
        }
        function close(): string { Panels.close(); return "ok"; }
        function quiet(): string {
            Notifications.silent = !Notifications.silent;
            return Notifications.silent ? "on" : "off";
        }
        function clear(): string { Notifications.clear(); return "ok"; }
        function record(): string { Recorder.toggle(); return "ok"; }
    }
}
