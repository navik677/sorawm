// Which optional programs are installed.
pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

Singleton {
    id: tools
    property var found: []
    property bool known: false
    function has(name) { return found.includes(name); }
    /// Again: something may have been installed since.
    function look() { search.running = true; }
    Process {
        id: search
        running: true
        command: ["sh", "-c", 'for name; do command -v "$name" >/dev/null && echo "$name"; done; true', "sh",
            "grim", "wl-copy", "tesseract", "zbarimg", "wf-recorder", "cliphist", "ddcutil", "songrec", "trans", "cava", "pw-record", "wvkbd-mobintl", "wvkbd-deskintl", "nmcli", "notify-send", "playerctl", "brightnessctl", "swaybg"]
        stdout: StdioCollector { onStreamFinished: { tools.found = text.trim().split("\n"); tools.known = true; } }
    }
}
