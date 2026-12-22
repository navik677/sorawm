// Minimal external sora shell: a warm Gruvbox/amber bottom bar driven by
// sora's IPC event stream (`sora-cli subscribe`).
//
// Layout: tags on the left (active highlighted, occupied dimmed amber),
// date/time in the center (`04 Nov   23:20`), and system stats on the right
// (language, CPU, MEM, BRI, VOL, WLAN). Popups are in Osd.qml.
//
// Lives outside the compositor on purpose: the only coupling to sora is
// the control socket reached through `sora-cli` (override with SORA_CLI).
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import QtQuick

ShellRoot {
    Theme { id: theme }

    Osd {
        id: osd
        background: Qt.alpha(theme.background, 0.94)
        frame: theme.outline
        foreground: theme.foreground
        accent: theme.accent
        alert: theme.alert
    }

    PanelWindow {
        id: bar
        anchors {
            bottom: true
            left: true
            right: true
        }
        exclusiveZone: 34
        implicitHeight: 34
        color: Qt.alpha(theme.background, 0.9)

        // Override with SORA_CLI=... if sora-cli lives elsewhere.
        readonly property string soraCli: {
            const env = Quickshell.env("SORA_CLI");
            return env && env.length > 0 ? env : "sora-cli";
        }

        // Gruvbox + amber until sora-wallpaper has written a theme.
        readonly property color bg: theme.background
        readonly property color surface: theme.surface
        readonly property color surfaceHover: theme.outline
        readonly property color fg: theme.foreground
        readonly property color muted: theme.muted
        readonly property color amber: theme.accent
        readonly property color red: theme.alert
        readonly property string monoFont: "JetBrains Mono, Iosevka, monospace"

        property int workspaceCount: 0
        property int activeWorkspace: 0
        property var occupiedTags: []
        property string layoutName: "spiral"

        property int cpuPercent: 0
        property real prevCpuTotal: -1
        property real prevCpuIdle: -1
        property string memPercent: "--"
        property string briPercent: "--"
        property string volText: "--"
        property string wlanSsid: "--"

        property string dateTimeText: ""

        function updateClock() {
            const now = new Date();
            const months = [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun",
                "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"
            ];
            const dd = String(now.getDate()).padStart(2, "0");
            const mon = months[now.getMonth()];
            const hh = String(now.getHours()).padStart(2, "0");
            const mm = String(now.getMinutes()).padStart(2, "0");
            bar.dateTimeText = dd + " " + mon + "   " + hh + ":" + mm;
        }

        Component.onCompleted: updateClock()

        function handleLine(rawLine) {
            const line = String(rawLine).trim();
            if (line.startsWith("workspace ")) {
                const m = line.match(/active=(\d+)\s+count=(\d+)/);
                if (m) {
                    bar.activeWorkspace = Number(m[1]);
                    bar.workspaceCount = Number(m[2]);
                }
                return;
            }
            if (line.startsWith("tags ")) {
                const m = line.match(
                    /active=(\d+)\s+occupied=(\S*)\s+layout=(\S+)\s+count=(\d+)/
                );
                if (m) {
                    bar.activeWorkspace = Number(m[1]);
                    bar.occupiedTags = m[2].length > 0
                        ? m[2].split(",").map(Number)
                        : [];
                    bar.layoutName = m[3];
                    bar.workspaceCount = Number(m[4]);
                }
                return;
            }
        }

        function handleStats(text) {
            const lines = String(text).trim().split("\n");
            for (const raw of lines) {
                const idx = raw.indexOf("=");
                if (idx < 0) continue;
                const key = raw.slice(0, idx);
                const value = raw.slice(idx + 1).trim();
                if (key === "cpu") {
                    const parts = value.split(/\s+/);
                    const total = Number(parts[0] || 0);
                    const idle = Number(parts[1] || 0);
                    if (bar.prevCpuTotal >= 0 && total > bar.prevCpuTotal) {
                        const dt = total - bar.prevCpuTotal;
                        const di = idle - bar.prevCpuIdle;
                        bar.cpuPercent = Math.max(
                            0,
                            Math.min(100, Math.round(((dt - di) / dt) * 100))
                        );
                    }
                    bar.prevCpuTotal = total;
                    bar.prevCpuIdle = idle;
                } else if (key === "mem") {
                    bar.memPercent = value.length > 0 ? value + "%" : "--";
                } else if (key === "bri") {
                    bar.briPercent = value.length > 0 ? value + "%" : "--";
                } else if (key === "vol") {
                    if (value.length === 0) {
                        bar.volText = "--";
                    } else if (value.endsWith("M")) {
                        bar.volText = "muted";
                    } else {
                        bar.volText = value + "%";
                    }
                } else if (key === "wlan") {
                    bar.wlanSsid = value.length > 0 ? value : "--";
                }
            }
        }

        // Event stream: workspace/tags updates without polling.
        Process {
            id: subscribe
            command: [bar.soraCli, "subscribe"]
            running: true
            stdout: SplitParser {
                splitMarker: "\n"
                onRead: data => { bar.handleLine(data); osd.handleLine(data); }
            }
            onExited: subscribeRestart.restart()
        }
        Timer {
            id: subscribeRestart
            interval: 1000
            onTriggered: subscribe.running = true
        }

        // System stats polled every 2 seconds via a single shell script.
        Process {
            id: statsProc
            running: false
            command: [
                "sh",
                "-c",
                `
pcpu=$(awk '/^cpu /{t=$2+$3+$4+$5+$6+$7+$8; i=$5+$6; printf "%s %s", t, i; exit}' /proc/stat 2>/dev/null)
set -- $pcpu
mem=$(awk '/^MemTotal:/{t=$2} /^MemAvailable:/{a=$2} END{if(t>0) printf "%d", (t-a)*100/t}' /proc/meminfo 2>/dev/null)
bri=""
for b in /sys/class/backlight/*/brightness; do
  [ -r "$b" ] || continue
  max=$(cat "\${b%/*}/max_brightness" 2>/dev/null)
  cur=$(cat "$b" 2>/dev/null)
  if [ -n "$max" ] && [ "$max" -gt 0 ] 2>/dev/null; then
    bri=$((cur * 100 / max))
    break
  fi
done
vol=$(wpctl get-volume @DEFAULT_AUDIO_SINK@ 2>/dev/null | awk '{v=int($2*100+0.5); if ($3 ~ /MUTED/) print v "M"; else print v}')
if [ -z "$vol" ]; then
  vol=$(pactl get-sink-volume @DEFAULT_SINK@ 2>/dev/null | awk 'match($0, /[0-9]+%/) {print substr($0, RSTART, RLENGTH-1); exit}')
fi
wlan=$(nmcli -t -f active,ssid dev wifi 2>/dev/null | awk -F: '$1=="yes" {print $2; exit}')
if [ -z "$wlan" ]; then wlan=$(iwgetid -r 2>/dev/null); fi
if [ -z "$wlan" ]; then wlan=$(iw dev 2>/dev/null | awk '$1=="ssid"{print substr($0, index($0,$2)); exit}'); fi
printf 'cpu=%s\\nmem=%s\\nbri=%s\\nvol=%s\\nwlan=%s\\n' "\${1:-0} \${2:-0}" "$mem" "$bri" "$vol" "$wlan"
`
            ]
            stdout: StdioCollector {
                onStreamFinished: bar.handleStats(text)
            }
        }
        Timer {
            interval: 2000
            running: true
            repeat: true
            triggeredOnStart: true
            onTriggered: {
                statsProc.running = false;
                statsProc.running = true;
            }
        }

        // Minute-precise clock: update every second so the displayed time is
        // always current after suspend/resume.
        Timer {
            interval: 1000
            running: true
            repeat: true
            triggeredOnStart: true
            onTriggered: bar.updateClock()
        }

        Rectangle {
            anchors.top: parent.top
            width: parent.width
            height: 1
            color: bar.surface
        }

        // Left: tags (1-based labels, 0-based IPC indices).
        Row {
            anchors.left: parent.left
            anchors.leftMargin: 10
            anchors.verticalCenter: parent.verticalCenter
            spacing: 6

            Repeater {
                model: bar.workspaceCount
                delegate: Rectangle {
                    readonly property bool isActive: bar.activeWorkspace === modelData
                    readonly property bool isOccupied: bar.occupiedTags.indexOf(modelData) >= 0
                    width: 24
                    height: 22
                    radius: 4
                    anchors.verticalCenter: parent.verticalCenter
                    color: isActive
                        ? bar.amber
                        : mouseArea.containsMouse
                          ? bar.surfaceHover
                          : isOccupied
                            ? bar.surface
                            : "transparent"
                    Text {
                        anchors.centerIn: parent
                        text: modelData + 1
                        color: isActive
                            ? bar.bg
                            : isOccupied
                              ? bar.amber
                              : bar.muted
                        font.family: bar.monoFont
                        font.pixelSize: 12
                        font.bold: isActive
                    }
                    MouseArea {
                        id: mouseArea
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked:
                            Quickshell.execDetached([
                                bar.soraCli,
                                "workspace",
                                String(modelData),
                            ])
                    }
                }
            }
        }

        // Center: date and time (`04 Nov   23:20`).
        Text {
            anchors.centerIn: parent
            text: bar.dateTimeText
            color: bar.fg
            font.family: bar.monoFont
            font.pixelSize: 12
            font.letterSpacing: 0.3
        }

        // Right: CPU, MEM, BRI, VOL, WLAN.
        Row {
            anchors.right: parent.right
            anchors.rightMargin: 10
            anchors.verticalCenter: parent.verticalCenter
            spacing: 14

            Text {
                visible: text.length > 0
                text: osd.layout.toUpperCase()
                color: bar.amber
                font.family: bar.monoFont
                font.pixelSize: 11
                font.bold: true
                anchors.verticalCenter: parent.verticalCenter
                MouseArea {
                    anchors.fill: parent
                    onClicked: Quickshell.execDetached([bar.soraCli, "keyboard", "next"])
                }
            }

            Row {
                spacing: 4
                anchors.verticalCenter: parent.verticalCenter
                Text {
                    text: "CPU"
                    color: bar.amber
                    font.family: bar.monoFont
                    font.pixelSize: 11
                    anchors.verticalCenter: parent.verticalCenter
                }
                Text {
                    text: bar.cpuPercent + "%"
                    color: bar.fg
                    font.family: bar.monoFont
                    font.pixelSize: 11
                    anchors.verticalCenter: parent.verticalCenter
                }
            }

            Row {
                spacing: 4
                anchors.verticalCenter: parent.verticalCenter
                Text {
                    text: "MEM"
                    color: bar.amber
                    font.family: bar.monoFont
                    font.pixelSize: 11
                    anchors.verticalCenter: parent.verticalCenter
                }
                Text {
                    text: bar.memPercent
                    color: bar.fg
                    font.family: bar.monoFont
                    font.pixelSize: 11
                    anchors.verticalCenter: parent.verticalCenter
                }
            }

            Row {
                spacing: 4
                anchors.verticalCenter: parent.verticalCenter
                Text {
                    text: "BRI"
                    color: bar.amber
                    font.family: bar.monoFont
                    font.pixelSize: 11
                    anchors.verticalCenter: parent.verticalCenter
                }
                Text {
                    text: bar.briPercent
                    color: bar.fg
                    font.family: bar.monoFont
                    font.pixelSize: 11
                    anchors.verticalCenter: parent.verticalCenter
                }
            }

            Row {
                spacing: 4
                anchors.verticalCenter: parent.verticalCenter
                Text {
                    text: "VOL"
                    color: bar.amber
                    font.family: bar.monoFont
                    font.pixelSize: 11
                    anchors.verticalCenter: parent.verticalCenter
                }
                Text {
                    text: bar.volText
                    color: bar.volText === "muted" ? bar.red : bar.fg
                    font.family: bar.monoFont
                    font.pixelSize: 11
                    anchors.verticalCenter: parent.verticalCenter
                }
            }

            Row {
                spacing: 4
                anchors.verticalCenter: parent.verticalCenter
                Text {
                    text: "WLAN"
                    color: bar.amber
                    font.family: bar.monoFont
                    font.pixelSize: 11
                    anchors.verticalCenter: parent.verticalCenter
                }
                Text {
                    text: bar.wlanSsid
                    color: bar.fg
                    font.family: bar.monoFont
                    font.pixelSize: 11
                    elide: Text.ElideRight
                    width: Math.min(implicitWidth, 110)
                    anchors.verticalCenter: parent.verticalCenter
                }
            }
        }
    }
}
