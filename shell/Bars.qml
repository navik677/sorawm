// The sound as bars, through `cava`; runs only while `active`.
import Quickshell.Io
import QtQuick

Row {
    id: bars
    property bool active: false
    readonly property int count: 24
    property var levels: []
    readonly property bool possible: Tools.has("cava")
    spacing: 2
    visible: possible

    Process {
        running: bars.active && bars.possible
        // The configuration through stdin: no file to clean up. `exec`: stopping reaches cava.
        command: ["sh", "-c", `exec cava -p /dev/stdin <<END
[general]
bars = ${bars.count}
framerate = 30
sleep_timer = 2
[output]
method = raw
raw_target = /dev/stdout
data_format = ascii
ascii_max_range = 100
channels = mono
[smoothing]
noise_reduction = 60
END`]
        onRunningChanged: if (!running) bars.levels = []
        stdout: SplitParser { onRead: line => bars.levels = line.trim().split(";").slice(0, bars.count).map(Number) }
    }
    Repeater {
        model: bars.count
        Item {
            required property int index
            width: (bars.width - (bars.count - 1) * bars.spacing) / bars.count
            height: bars.height
            Rectangle {
                anchors.bottom: parent.bottom
                width: parent.width
                height: Math.max(2, parent.height * (bars.levels[parent.index] || 0) / 100)
                radius: Math.min(Theme.radius, 2)
                color: Theme.accentDim
                Behavior on height { NumberAnimation { duration: 60 } }
            }
        }
    }
}
