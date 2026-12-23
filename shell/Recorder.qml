// Screen recording with wf-recorder: everything or a part, with or without sound.
pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

Singleton {
    id: recorder
    readonly property bool running: process.running
    readonly property bool available: Tools.has("wf-recorder")
    property string file: ""
    /// Seconds since it began.
    property int seconds: 0
    /// "none", "system" (what one hears) or "microphone".
    readonly property string sound: Theme.settings["shell.record_sound"] ?? "none"

    function toggle() { if (running) stop(); else start(""); }
    // SIGINT lets it finish the file.
    function stop() { process.signal(2); }
    /// `region`: "x,y WxH" among all screens, or "" for the whole screen.
    function start(region) {
        if (running || !available) return;
        const directory = Quickshell.env("HOME") + "/Videos/Recordings";
        file = directory + "/recording_" + Qt.formatDateTime(new Date(), "yyyyMMdd_HH-mm-ss") + ".mp4";
        // Without a name wf-recorder asks which screen, on a terminal nobody sees.
        const options = region ? ["-g", region] : Sora.outputs.length > 1 && Sora.output ? ["-o", Sora.output.name] : [];
        if (sound === "system" && System.sink) options.push("-a" + System.sink.name + ".monitor");
        else if (sound === "microphone" && System.source) options.push("-a" + System.source.name);
        seconds = 0;
        process.command = ["sh", "-c", 'mkdir -p "$1" && shift && exec wf-recorder "$@"', "sh", directory, "-f", file].concat(options);
        process.running = true;
    }
    Timer { interval: 1000; repeat: true; running: recorder.running; onTriggered: recorder.seconds++ }
    Process {
        id: process
        onExited: code => Quickshell.execDetached(["sh", "-c", `
if [ "$1" != 0 ] || [ ! -s "$2" ]; then exec notify-send -a sora "Recording failed" "$2"; fi
case $(notify-send -a sora -A default=Play -A folder=Folder "Recording saved" "$(basename "$2")") in
default) xdg-open "$2" ;; folder) xdg-open "$(dirname "$2")" ;; esac`, "sh", String(code), recorder.file])
    }
}
