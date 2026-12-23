// Screenshots: takes the picture that `Snip` shows, and does something with the
// part that was chosen.
pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

Singleton {
    id: shots

    /// What to do with the chosen part. `needs`: a program.
    readonly property var actions: [
        { name: "copy", text: "COPY", hint: "Copy and save" },
        { name: "edit", text: "DRAW", hint: "Draw on it first" },
        { name: "text", text: "TEXT", hint: "Read the text in it", needs: "tesseract" },
        { name: "qr", text: "QR", hint: "Read a QR code", needs: "zbarimg" },
        { name: "record", text: "RECORD", hint: "Record a video of it", needs: "wf-recorder" },
        { name: "colour", text: "COLOUR", hint: "Copy a colour" }
    ].filter(action => !action.needs || Tools.has(action.needs))
    property string action: "copy"
    /// The frozen screen is being shown.
    property bool open: false
    property string problem: ""
    /// The picture of the whole screen; another name every time, or it is cached.
    property string picture: ""
    property var windows: []
    /// The screen in the picture: { name, workspace, x, y, ... }, null when unknown.
    property var output: null
    property string whole: ""

    readonly property string runtime: Quickshell.env("XDG_RUNTIME_DIR") || "/tmp"

    function begin(what) {
        Tools.look();
        const name = what || "copy";
        problem = "";
        if (!Tools.has("grim") || !Tools.has("wl-copy")) { problem = "grim and wl-clipboard are needed"; tell("No screenshot", problem); return false; }
        const known = ["copy", "edit", "text", "qr", "record", "colour"].includes(name);
        if (name !== "screen" && name !== "window" && !known) return false;
        if (known && !actions.some(action => action.name === name)) {
            problem = ({ text: "tesseract", qr: "zbar", record: "wf-recorder" })[name] + " is not installed";
            tell("Not possible", problem);
            return false;
        }
        if (open || settle.running || list.running || take.running) return true;
        action = known ? name : "copy";
        whole = known ? "" : name;
        Panels.close();
        // The panel must have left the picture.
        settle.interval = Panels.current || lately.running ? 250 : 1;
        settle.restart();
        return true;
    }
    Connections { target: Panels; function onCurrentChanged() { lately.restart(); } }
    Timer { id: lately; interval: 400 }
    Timer {
        id: settle
        onTriggered: {
            shots.forget();
            take.file = shots.runtime + "/sora-shot-" + Date.now() + ".png";
            shots.windows = [];
            shots.output = Sora.output;
            list.running = true;
        }
    }
    Process {
        id: take
        // Fast, and only for a moment on disk.
        property string file: ""
        command: ["grim", "-l", "0"].concat(shots.output ? ["-o", shots.output.name] : [], file)
        onExited: code => {
            if (code) { shots.tell("No screenshot", "grim failed"); return; }
            if (shots.whole === "screen") { shots.finish(file, "copy"); return; }
            shots.picture = file;
            shots.open = true;
        }
    }
    Process {
        id: list
        command: [Sora.cli, "windows"]
        // Where the windows are, and only then the picture of them.
        onExited: take.running = true
        stdout: StdioCollector {
            onStreamFinished: {
                // Topmost first.
                try { shots.windows = JSON.parse(text).filter(window => window.visible && (!shots.output || window.workspace === shots.output.workspace)).reverse(); }
                catch (error) { shots.windows = []; }
            }
        }
    }

    function close() { open = false; forget(); }
    function forget() {
        if (picture) Quickshell.execDetached(["rm", "-f", picture]);
        picture = "";
    }
    function tell(title, text) { Quickshell.execDetached(["notify-send", "-a", "sora", "--", title, text]); }

    /// `file` is the part that was chosen; it is moved away or deleted.
    function finish(file, action) {
        const run = script => Quickshell.execDetached(["sh", "-c", script, "sh", file, folder]);
        if (action === "text") run(`
langs=$(tesseract --list-langs 2>/dev/null | sed 1d | grep -vx osd | paste -sd+)
text=$(tesseract "$1" - -l "\${langs:-eng}" 2>/dev/null | sed '/^[[:space:]]*$/d'); rm -f "$1"
if [ -n "$text" ]; then printf %s "$text" | wl-copy; notify-send -a sora -- "Text copied" "$text"; else notify-send -a sora "No text found"; fi`);
        else if (action === "qr") run(`
text=$(zbarimg -q --raw "$1"); rm -f "$1"
if [ -n "$text" ]; then printf %s "$text" | wl-copy; notify-send -a sora -- "Code copied" "$text"; else notify-send -a sora "No code found"; fi`);
        else run(`
mkdir -p "$2" && to="$2/$(date +%Y-%m-%d_%H-%M-%S).png" && cp "$1" "$to" || { notify-send -a sora "Screenshot not saved" "$2"; to=$1; }
wl-copy -t image/png <"$to"
answer=$(notify-send -a sora -i "$to" -A default=Open -A folder=Folder -- "Screenshot copied" "$(basename "$to")")
case $answer in default) xdg-open "$to" ;; folder) xdg-open "$2" ;; esac
[ "$to" = "$1" ] || rm -f "$1"`);
    }
    readonly property string folder: {
        const set = Theme.settings["shell.screenshots"] ?? "";
        const home = Quickshell.env("HOME");
        return set ? set.replace(/^~(?=\/|$)/, home) : (Quickshell.env("XDG_PICTURES_DIR") || home + "/Pictures") + "/Screenshots";
    }
}
