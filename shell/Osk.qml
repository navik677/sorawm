// The on-screen keyboard: `wvkbd`, in the colours of the theme.
pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

Singleton {
    id: osk
    readonly property string program: ["wvkbd-mobintl", "wvkbd-deskintl"].find(name => Tools.has(name)) ?? ""
    readonly property bool shown: keyboard.running
    function toggle() {
        if (!program) return false;
        keyboard.running = !keyboard.running;
        return true;
    }
    function hex(colour) { return String(Qt.rgba(colour.r, colour.g, colour.b, 1)).slice(1); }
    Process {
        id: keyboard
        command: [osk.program, "-L", "300", "--fn", Theme.font + " 16", "--bg", osk.hex(Theme.background), "--fg", osk.hex(Theme.surface), "--fg-sp", osk.hex(Theme.background),
            "--press", osk.hex(Theme.accent), "--press-sp", osk.hex(Theme.accent), "--text", osk.hex(Theme.foreground), "--text-sp", osk.hex(Theme.accent)]
    }
}
