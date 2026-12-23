// Brightness of displays with a cable, through DDC/CI (`ddcutil`). Asking takes a
// second or two, so it happens only when the right panel opens.
pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

Singleton {
    id: displays
    /// { bus, name, value (0..1), most }
    property var list: []
    readonly property bool possible: Tools.has("ddcutil") && Quickshell.screens.some(screen => !/^(eDP|LVDS|DSI)/.test(screen.name))
    onPossibleChanged: if (!possible) list = []
    property real asked: 0

    function look() {
        if (!possible || search.running || set.running || Date.now() - asked < 10000) return;
        asked = Date.now();
        search.running = true;
    }
    Process {
        id: search
        command: ["sh", "-c", `
timeout 20 ddcutil detect --brief 2>/dev/null | awk '
    /^Display/ {on=1} /^[^ ]/ && !/^Display/ {on=0}
    on && /I2C bus:/ {sub(/.*i2c-/, ""); bus=$0}
    on && /Monitor:/ {sub(/.*Monitor: */, ""); print bus "\t" $0}' |
while IFS="$(printf '\\t')" read -r bus name; do
    level=$(timeout 5 ddcutil --bus "$bus" --brief getvcp 10 2>/dev/null </dev/null) && printf '%s\\t%s\\t%s\\n' "$bus" "$level" "$name"
done`]
        stdout: StdioCollector {
            onStreamFinished: displays.list = text.split("\n").map(line => line.match(/^(\d+)\tVCP 10 C (\d+) (\d+)\t(.*)$/)).filter(found => found && Number(found[3]) > 0)
                .map(found => ({ bus: found[1], value: Number(found[2]) / Number(found[3]), most: Number(found[3]), name: found[4].split(":")[1] || "Display" }))
        }
    }

    /// Bus -> the level that is still to be set; the way to a display is slow.
    property var waiting: ({})
    function setBrightness(display, value) {
        const level = Math.round(Math.max(0.01, Math.min(1, value)) * display.most);
        list = list.map(other => other.bus === display.bus ? Object.assign({}, other, { value: level / display.most }) : other);
        waiting[display.bus] = level;
        next();
    }
    function next() {
        const bus = Object.keys(waiting)[0];
        if (set.running || bus === undefined) return;
        set.command = ["timeout", "5", "ddcutil", "--bus", bus, "--noverify", "setvcp", "10", String(waiting[bus])];
        delete waiting[bus];
        set.running = true;
    }
    Process { id: set; onExited: displays.next() }
}
