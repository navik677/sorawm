// Which programs use the processor right now. Reads /proc only while `active`.
pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

Singleton {
    id: processes
    property bool active: false
    /// { name, cpu (percent of the whole machine), memory (bytes) }, busiest first.
    property var busiest: []
    property var last: null

    onActiveChanged: { last = null; if (active) read.running = true; }
    // Usage is a difference: the first one comes soon, the others calmly.
    Timer { interval: processes.busiest.length && processes.last ? 2000 : 600; running: processes.active; repeat: true; onTriggered: read.running = true }

    function parse(text) {
        const all = {};
        let total = 0;
        for (const line of text.split("\n")) {
            const kind = line[0];
            if (kind === "c") total = line.split(/\s+/).slice(1, 9).reduce((sum, value) => sum + Number(value), 0);
            else if (kind === "e") {
                const [, pid, exe] = line.match(/^e \/proc\/(\d+) (.*)$/) ?? [];
                if (all[pid]) all[pid].exe = exe;
            } else if (kind === "m") {
                const [, pid, size] = line.match(/^m\/proc\/(\d+)\/status:RssAnon:\s+(\d+)/) ?? [];
                if (all[pid]) all[pid].memory = size * 1024;
            } else {
                // The name is in parentheses and may contain anything.
                const from = line.indexOf("("), to = line.lastIndexOf(")");
                if (from < 0) continue;
                const rest = line.slice(to + 2).split(" ");
                all[line.slice(0, from - 1)] = { name: line.slice(from + 1, to), parent: rest[1], ticks: Number(rest[11]) + Number(rest[12]), start: rest[19], exe: "", memory: 0 };
            }
        }
        const before = last;
        last = { all: all, total: total };
        if (!before || total <= before.total) return;
        const groups = {};
        for (const pid in all) {
            const it = all[pid], old = before.all[pid];
            // Helpers of a browser count as the browser.
            let first = it;
            while (first.exe && all[first.parent]?.exe === first.exe) first = all[first.parent];
            const group = groups[first.name] ?? (groups[first.name] = { name: first.name, cpu: 0, memory: 0 });
            // A number may be used again by a new process.
            group.cpu += old && old.start === it.start ? Math.max(0, it.ticks - old.ticks) : 0;
            group.memory += it.memory;
        }
        busiest = Object.values(groups).sort((a, b) => b.cpu - a.cpu || b.memory - a.memory).slice(0, 5)
            .map(group => ({ name: group.name, cpu: group.cpu / (total - before.total) * 100, memory: group.memory }));
    }
    Process {
        id: read
        command: ["sh", "-c", `
head -n 1 /proc/stat
cat /proc/[0-9]*/stat
find /proc -maxdepth 2 -path '/proc/[0-9]*' -name exe -printf 'e %h %l\\n'
grep -H '^RssAnon' /proc/[0-9]*/status | sed 's/^/m/'`]
        stderr: StdioCollector {}
        stdout: StdioCollector { onStreamFinished: if (processes.active) processes.parse(text) }
    }
}
