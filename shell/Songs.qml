// Which song is playing: ten seconds of what the speakers play go to `songrec`, which
// sends a fingerprint of them, no sound, to Shazam.
pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

Singleton {
    id: songs
    readonly property bool possible: Tools.has("songrec") && Tools.has("pw-record")
    readonly property bool listening: hear.running
    function listen() { if (possible && !listening) hear.running = true; }
    Process {
        id: hear
        command: ["sh", "-c", `umask 077
file=$(mktemp "\${XDG_RUNTIME_DIR:-/tmp}/sora-song.XXXXXX.wav") || exit 1
trap 'rm -f -- "$file"' EXIT
timeout -s INT 10 pw-record -P '{ stream.capture.sink = true }' "$file"
timeout 30 songrec recognize "$file"`]
        stdout: StdioCollector { id: name }
        onExited: {
            const song = name.text.trim().split("\n")[0].slice(0, 200);
            Quickshell.execDetached(["notify-send", "-a", "Song", "--", song || "Not recognised", song ? "Playing now" : "Nothing was heard, or nobody knows it"]);
        }
    }
}
