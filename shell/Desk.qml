// To-do list, notes and a timer. Kept in a file only the user can read.
pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

Singleton {
    id: desk
    /// { text, done }
    property var tasks: []
    property string notes: ""
    /// When the timer ends, ms; 0: none runs.
    property real end: 0
    property real length: 0
    property real now: Date.now()
    readonly property int left: end ? Math.max(0, Math.ceil((end - now) / 1000)) : 0
    readonly property int open: tasks.filter(task => !task.done).length

    function clock(seconds) {
        const hours = Math.floor(seconds / 3600), minutes = Math.floor(seconds % 3600 / 60), two = n => String(n).padStart(2, "0");
        return (hours ? hours + ":" + two(minutes) : minutes) + ":" + two(seconds % 60);
    }

    function add(text) { if (text.trim()) { tasks = tasks.concat({ text: text.trim().slice(0, 500), done: false }); save(); } }
    function toggle(index) { tasks = tasks.map((task, i) => i === index ? { text: task.text, done: !task.done } : task); save(); }
    function remove(index) { tasks = tasks.filter((task, i) => i !== index); save(); }
    function clearDone() { tasks = tasks.filter(task => !task.done); save(); }
    function write(text) { if (text !== notes) { notes = text; save(); } }

    function start(minutes) {
        now = Date.now();
        length = minutes * 60000;
        end = now + length;
        save();
    }
    function longer(minutes) { if (end) { end += minutes * 60000; length += minutes * 60000; save(); } }
    function stop() { end = 0; save(); }
    Timer {
        interval: 1000; repeat: true; triggeredOnStart: true
        running: desk.end > 0
        onTriggered: {
            desk.now = Date.now();
            if (desk.now < desk.end) return;
            desk.stop();
            Quickshell.execDetached(["notify-send", "-a", "Timer", "-u", "critical", "Time is up", Math.round(desk.length / 60000) + " min"]);
        }
    }

    readonly property string file: (Quickshell.env("XDG_STATE_HOME") || Quickshell.env("HOME") + "/.local/state") + "/sora/desk.json"
    /// Nothing is written before the old file was read, or when it is broken.
    property bool loaded: false
    function save() { if (loaded) later.restart(); }
    Timer { id: later; interval: 500; onTriggered: store.setText(JSON.stringify({ tasks: desk.tasks, notes: desk.notes, end: desk.end, length: desk.length })) }
    Process {
        running: true
        command: ["sh", "-c", 'umask 077; mkdir -p "${1%/*}" && { [ -s "$1" ] || echo "{}" >"$1"; } && chmod 600 "$1"', "sh", desk.file]
        onExited: store.path = desk.file
    }
    FileView {
        id: store
        atomicWrites: false
        printErrors: false
        onLoaded: {
            if (desk.loaded) return;
            try {
                const old = JSON.parse(text());
                desk.tasks = (old.tasks ?? []).map(task => ({ text: String(task.text), done: !!task.done })).concat(desk.tasks);
                desk.notes = desk.notes || String(old.notes ?? "");
                desk.length = Number(old.length) || 0;
                desk.end = desk.end || Number(old.end) || 0;
                desk.loaded = true;
            } catch (error) { console.warn("desk.json:", error); }
        }
    }
}
