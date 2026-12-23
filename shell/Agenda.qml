// Appointments out of iCalendar files, folders of them, or addresses:
// `[shell] calendars`, separated by commas. Only read, and only while somebody looks.
pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick
import "ics.js" as Ics

Singleton {
    id: agenda
    readonly property var sources: (Theme.settings["shell.calendars"] ?? "").split(",").map(part => part.trim()).filter(part => part)
    readonly property bool wanted: sources.length > 0
    /// The panel is open.
    property bool active: false
    /// First day of the month that is shown.
    property date month: new Date()
    /// Day -> [{ title, place, time, whole, order }]
    property var days: ({})
    property string problem: ""
    property var events: []

    function key(date) { return Ics.day(date.getFullYear(), date.getMonth() + 1, date.getDate()); }
    function of(date) { return days[key(date)] ?? []; }

    property real readAt: 0
    onSourcesChanged: { readAt = 0; events = []; days = {}; if (active) read(); }
    onActiveChanged: if (active) read()
    onMonthChanged: sort()
    function read() {
        if (!wanted || reader.running || Date.now() - readAt < 60000) return;
        readAt = Date.now();
        const quoted = text => '"' + text.replace(/[\r\n]/g, "").replace(/\\/g, "\\\\").replace(/"/g, '\\"') + '"';
        const web = sources.map(source => source.replace(/^webcal:/, "https:")).filter(source => /^https:\/\//.test(source));
        reader.input = web.map(source => "url = " + quoted(source)).join("\n") + "\n";
        reader.command = ["sh", "-c", `
web=$1; shift
for path; do
    case $path in "~/"*) path=$HOME/\${path#??};; esac
    [ -e "$path" ] || { echo "No $path" >&2; continue; }
    find -L "$path" -maxdepth 4 -type f -name "*.ics" -size -20M 2>/dev/null | head -n 5000 | while IFS= read -r file; do cat -- "$file"; echo; done
done
[ "$web" = 0 ] || exec curl -fsSL --proto "=https" --connect-timeout 10 --max-time 60 --max-filesize 20000000 -K -`, "sh", String(web.length)].concat(sources.filter(source => !/^(https|webcal):/.test(source)));
        reader.stdinEnabled = true;
        reader.running = true;
    }
    Process {
        id: reader
        property string input: ""
        // Private addresses are secrets, and everybody can read arguments.
        onStarted: { write(input); input = ""; stdinEnabled = false; }
        stdout: StdioCollector { id: calendars }
        stderr: StdioCollector { id: complaint }
        onExited: {
            // The message of curl may hold no address, that of the shell a path.
            agenda.problem = complaint.text.trim().split("\n")[0].replace(/^curl: \(\d+\) /, "").replace(/https?:\S+/g, "…");
            try { agenda.events = Ics.parse(calendars.text); } catch (error) { console.warn("calendars:", error); }
            agenda.sort();
        }
    }

    // The zones: `date` knows them, this script engine does not.
    property var found: []
    function sort() {
        if (!events.length) { days = {}; return; }
        if (clock.running) { clock.again = true; return; }
        const first = Ics.day(month.getFullYear(), month.getMonth() + 1, 1);
        found = Ics.expand(events, first - 7, first + 42).slice(0, 3000);
        clock.input = found.map((one, i) => "@" + 2 * i + "\n" + Ics.asked(one.start) + "\n@" + (2 * i + 1) + "\n" + Ics.asked(one.end) + "\n").join("");
        clock.stdinEnabled = true;
        clock.running = true;
    }
    Process {
        id: clock
        property string input: ""
        property bool again: false
        command: ["date", "-f", "-", "+%s %Y %m %d %H:%M"]
        onStarted: { write(input); input = ""; stdinEnabled = false; }
        stdout: StdioCollector { id: times }
        onExited: {
            if (again) { again = false; agenda.sort(); return; }
            // Before every time its number, as a time soon after 1970: a time that
            // does not exist has no line.
            const known = [];
            let at = -1;
            for (const line of times.text.trim().split("\n")) {
                const part = line.split(" "), seconds = Number(part[0]);
                if (at < 0) { at = seconds; continue; }
                if (seconds === at + 1 && seconds < 6000) { at = seconds; continue; }
                known[at] = { seconds: seconds, day: Ics.day(+part[1], +part[2], +part[3]), clock: part[4] };
                at = -1;
            }
            const days = {};
            agenda.found.forEach((one, i) => {
                const start = known[2 * i], end = known[2 * i + 1] ?? start;
                if (!start) return;
                // What ends at midnight does not touch the next day.
                const last = Math.max(start.day, end.day - (end.clock === "00:00" && end.seconds > start.seconds ? 1 : 0));
                for (let day = start.day; day <= Math.min(last, start.day + 400); day++)
                    (days[day] = days[day] ?? []).push({
                        title: one.title, place: one.place, whole: one.start.whole || day > start.day && day < last,
                        time: one.start.whole || day > start.day && day < last ? "" : day === start.day ? start.clock : "→ " + end.clock,
                        order: day === start.day && !one.start.whole ? start.seconds : 0
                    });
            });
            for (const day in days) days[day].sort((a, b) => a.order - b.order || a.title.localeCompare(b.title));
            agenda.days = days;
        }
    }
}
