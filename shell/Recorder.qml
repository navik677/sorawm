// Screen recording with wf-recorder.
pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

Singleton {
    id: recorder
    readonly property bool running: process.running
    property bool available: false
    property string file: ""

    function toggle() {
        // SIGINT lets it finish the file.
        if (process.running) { process.signal(2); return; }
        const directory = Quickshell.env("HOME") + "/Videos/Recordings";
        file = directory + "/recording_" + Qt.formatDateTime(new Date(), "yyyyMMdd_HH-mm-ss") + ".mp4";
        process.command = ["sh", "-c", 'mkdir -p "$1" && exec wf-recorder -f "$2"', "sh", directory, file];
        process.running = true;
    }
    Process {
        id: process
        onExited: code => Quickshell.execDetached(["notify-send", "-a", "sora", code === 0 ? "Recording saved" : "Recording failed", recorder.file])
    }
    Process { command: ["sh", "-c", "command -v wf-recorder"]; running: true; onExited: code => recorder.available = code === 0 }
}
