// A module of the bar by its name, see `Look.modules`.
import Quickshell
import Quickshell.Services.SystemTray
import Quickshell.Widgets
import QtQuick

Loader {
    id: module
    required property string modelData
    /// Space for the window title.
    property real room: 300
    readonly property var all: ({
        launcher, workspaces, title, media, date, clock, weather, tray, recorder, timer, privacy, tasks, awake, night, keyboard, profile, ai,
        cpu, memory, battery, brightness, volume, network, messages, theme, settings, power
    })
    visible: item?.shown ?? false
    sourceComponent: all[modelData] ?? own
    Component {
        id: own
        BarItem {
            shown: value !== ""
            word: Custom.option(module.modelData, "word")
            icon: Custom.option(module.modelData, "icon")
            value: Custom.texts[module.modelData] ?? ""
            maximumWidth: 240
            button: Custom.option(module.modelData, "click") !== ""
            onClicked: Custom.click(module.modelData)
        }
    }

    component Moves: Transition {
        // Also finishes an `add` it interrupts.
        NumberAnimation { properties: "x,y"; duration: Motion.leave; easing.type: Easing.OutCubic }
        NumberAnimation { property: "opacity"; to: 1; duration: Motion.quick }
    }

    Component { id: launcher; BarItem { word: "RUN"; icon: "\uf002"; onClicked: Panels.toggle("launcher") } }
    // The active workspace plus every occupied one.
    Component {
        id: workspaces
        Grid {
            id: places
            readonly property bool shown: true
            /// The one on this screen.
            readonly property int here: Sora.workspaceOn(QsWindow.window?.screen?.name ?? "")
            columns: Look.vertical ? 1 : 99
            spacing: Math.max(2, Look.spacing)
            horizontalItemAlignment: Grid.AlignHCenter
            verticalItemAlignment: Grid.AlignVCenter
            add: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Motion.quick } }
            move: Moves {}
            Repeater {
                model: Sora.count
                Box {
                    required property int index
                    readonly property bool active: index === places.here
                    readonly property bool used: Sora.occupied.includes(index) || Sora.outputs.some(output => output.workspace === index)
                    readonly property bool dot: Look.workspaces === "dots"
                    readonly property int thick: Math.max(8, Look.fontSize - 3)
                    readonly property int far: active ? thick * 2.4 : thick
                    visible: active || used || index < Look.always
                    flat: Look.style !== "boxes"
                    bare: Look.style === "plain"
                    padding: 2
                    implicitWidth: dot ? (Look.vertical ? thick : far) : Look.vertical ? Look.size - 6 : Look.fontSize + 21
                    implicitHeight: dot ? (Look.vertical ? far : thick) : Look.vertical ? Look.fontSize + 12 : Look.size - 6
                    label.font.pixelSize: Look.fontSize
                    text: dot ? "" : Look.workspaces === "roman" ? ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"][index] ?? index + 1
                        : Look.workspaces === "kanji" ? "一二三四五六七八九十"[index] ?? index + 1 : index + 1
                    on: active || dot
                    tint: active ? Theme.accent : used ? Theme.accentDim : dot ? Theme.outline : Theme.muted
                    Behavior on implicitWidth { NumberAnimation { duration: Motion.quick; easing.type: Easing.OutCubic } }
                    Behavior on implicitHeight { NumberAnimation { duration: Motion.quick; easing.type: Easing.OutCubic } }
                    onClicked: Sora.call("workspace", index)
                    onScrolled: step => {
                        const used = [...new Set(Sora.occupied.concat(places.here))].sort((a, b) => a - b);
                        const next = used[used.indexOf(places.here) - step];
                        if (next !== undefined) Sora.call("workspace", next);
                    }
                }
            }
        }
    }
    // Text along the bar only: a narrow one at the side has no room for it.
    Component { id: title; BarItem { shown: Sora.title !== "" && !Look.vertical; button: false; value: Sora.title; tint: Theme.muted; maximumWidth: Math.max(0, module.room) } }
    Component {
        id: media
        BarItem {
            readonly property var player: Media.player
            shown: !!player?.trackTitle
            word: "♪"
            icon: "\uf001"
            value: Look.vertical ? "" : player?.trackTitle ?? ""
            maximumWidth: 240
            tint: player?.isPlaying ? Theme.accent : Theme.muted
            onClicked: mouse => { if (mouse.button === Qt.LeftButton) Panels.toggle("top"); else if (player?.canTogglePlaying) player.togglePlaying(); }
            onScrolled: step => { if (step < 0 && player?.canGoNext) player.next(); else if (step > 0 && player?.canGoPrevious) player.previous(); }
        }
    }
    Component {
        id: date
        BarItem {
            icon: "\uf073"
            value: Qt.locale("en_US").toString(day.date, Look.vertical ? "dd\nMMM" : Look.date)
            onClicked: Panels.toggle("top")
            SystemClock { id: day; precision: SystemClock.Minutes }
        }
    }
    Component {
        id: clock
        BarItem {
            icon: "\uf017"
            value: Qt.locale("en_US").toString(now.date, Look.vertical ? Look.clock.replace(/[: ]+/g, "\n") : Look.clock)
            tint: Theme.accentDim
            onClicked: Panels.toggle("top")
            SystemClock { id: now; precision: Look.clock.includes("s") ? SystemClock.Seconds : SystemClock.Minutes }
        }
    }
    Component { id: weather; BarItem { shown: Weather.ready; icon: "\uf0c2"; value: Weather.temperature + "°"; onClicked: Panels.toggle("top") } }
    Component {
        id: tray
        Grid {
            readonly property bool shown: SystemTray.items.values.length > 0
            columns: Look.vertical ? 1 : 99
            spacing: Look.spacing
            Repeater {
                model: SystemTray.items
                Rectangle {
                    id: item
                    required property SystemTrayItem modelData
                    width: Look.vertical ? Look.size - 6 : 26
                    height: Look.vertical ? 26 : Look.size - 6
                    radius: Math.min(Theme.radius, height / 2)
                    color: hover.containsMouse ? Theme.surface : Look.style === "boxes" ? Theme.panel : "transparent"
                    border { width: Look.style === "boxes" ? 1 : 0; color: Theme.outline }
                    Behavior on color { Tint {} }
                    IconImage { anchors.centerIn: parent; implicitSize: Look.fontSize + 1; source: item.modelData.icon }
                    QsMenuAnchor {
                        id: menu
                        menu: item.modelData.menu
                        anchor.item: item
                        // Away from the edge of the screen.
                        anchor.edges: ({ bottom: Edges.Top | Edges.Left, top: Edges.Bottom | Edges.Left, left: Edges.Top | Edges.Right, right: Edges.Top | Edges.Left })[Look.position]
                        anchor.gravity: ({ bottom: Edges.Top | Edges.Right, top: Edges.Bottom | Edges.Right, left: Edges.Bottom | Edges.Right, right: Edges.Bottom | Edges.Left })[Look.position]
                    }
                    MouseArea {
                        id: hover
                        anchors.fill: parent
                        hoverEnabled: true
                        acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
                        onClicked: mouse => {
                            if (item.modelData.hasMenu && (mouse.button === Qt.RightButton || item.modelData.onlyMenu)) menu.open();
                            else if (mouse.button === Qt.MiddleButton) item.modelData.secondaryActivate();
                            else item.modelData.activate();
                        }
                    }
                }
            }
        }
    }
    // A program listens, films, or sees the screen.
    Component {
        id: privacy
        BarItem {
            readonly property var used: Privacy.used
            shown: used.length > 0
            word: used.map(use => use.word).join(" ")
            icon: used.map(use => use.icon).join(" ")
            on: true
            tint: Theme.alert
            // Who it is.
            onClicked: Privacy.tell()
        }
    }
    Component { id: tasks; Tasks { readonly property bool shown: count > 0; size: Look.size - 6; vertical: Look.vertical } }
    Component { id: awake; BarItem { shown: Sora.awake; word: "AWAKE"; icon: "\uf0f4"; on: true; onClicked: Sora.call("awake", "off") } }
    Component { id: night; BarItem { shown: Sora.nightMode !== "off"; word: Look.vertical ? "WRM" : "WARM"; icon: "\uf0eb"; on: Sora.night; onClicked: Sora.call("nightlight", "toggle") } }
    Component { id: recorder; BarItem { shown: Recorder.running; word: "REC"; value: Look.vertical ? "" : Math.floor(Recorder.seconds / 60) + ":" + String(Recorder.seconds % 60).padStart(2, "0"); icon: "\uf111"; on: true; tint: Theme.alert; onClicked: Recorder.toggle() } }
    Component { id: timer; BarItem { shown: Desk.end > 0; word: Look.vertical ? "" : "TIMER"; icon: "\uf017"; value: Desk.clock(Desk.left); onClicked: Panels.toggle("desk") } }
    Component {
        id: keyboard
        BarItem {
            shown: Sora.keyboard !== ""
            icon: "\uf11c"
            value: Sora.keyboard.toUpperCase()
            tint: Sora.caps ? Theme.alert : Theme.accent
            onClicked: Sora.call("keyboard", "next")
        }
    }
    Component {
        id: profile
        BarItem {
            // P1 saver, P2 balanced, P3 performance.
            icon: "\uf0e7"
            value: "P" + (System.profile === "Performance" ? 3 : System.profile === "Balanced" ? 2 : 1)
            onClicked: System.nextProfile()
        }
    }
    Component { id: ai; BarItem { shown: Chat.url !== ""; word: "AI"; icon: "\uf0eb"; value: !Ai.url ? "" : Ai.status === "up" ? "●" : "○"; tint: Ai.url ? Ai.tint : Theme.accent; onClicked: Panels.toggle("chat") } }
    Component { id: cpu; BarItem { word: "CPU"; icon: "\uf2db"; value: System.cpu + "%"; onClicked: Panels.toggle("dashboard") } }
    Component { id: memory; BarItem { word: "MEM"; icon: "\uf1c0"; value: System.memoryUsed.toFixed(1) + (Look.vertical ? "" : "G"); onClicked: Panels.toggle("dashboard") } }
    Component {
        id: battery
        BarItem {
            shown: System.charge >= 0
            word: System.charging ? "CHR" : "BAT"
            icon: System.charging ? "\uf1e6" : ["\uf244", "\uf243", "\uf242", "\uf241", "\uf240"][Math.max(0, Math.min(4, Math.round(System.charge / 25)))]
            value: System.charge + "%"
            tint: System.charge <= 15 && !System.charging ? Theme.alert : Theme.accent
            onClicked: Panels.toggle("dashboard")
        }
    }
    Component {
        id: brightness
        BarItem {
            shown: System.brightness >= 0
            word: "BRI"
            icon: "\uf185"
            value: Math.round(System.brightness * 100) + "%"
            onClicked: Panels.toggle("sidebar")
            onScrolled: step => System.setBrightness(System.brightness + step * 0.05)
        }
    }
    Component {
        id: volume
        BarItem {
            readonly property bool muted: System.output?.muted ?? false
            word: muted && !Look.vertical ? "MUTED" : "VOL"
            icon: muted ? "\uf026" : "\uf028"
            value: !System.output ? "--" : muted ? (Look.vertical ? "off" : "") : Math.round(System.output.volume * 100) + "%"
            tint: Theme.accentDim
            onClicked: mouse => {
                if (mouse.button === Qt.LeftButton) Panels.toggle("sidebar");
                else if (System.output) System.output.muted = !System.output.muted;
            }
            onScrolled: step => { if (System.output) System.setVolume(System.output, System.output.volume + step * 0.05); }
        }
    }
    Component {
        id: network
        BarItem {
            word: Look.vertical ? "NET" : ""
            icon: System.network ? "\uf1eb" : "\uf071"
            value: Look.vertical ? (System.network ? "on" : "off") : System.network || "OFFLINE"
            maximumWidth: 120
            tint: System.network ? Theme.accentDim : Theme.alert
            onClicked: Panels.toggle("sidebar")
        }
    }
    Component {
        id: messages
        BarItem {
            readonly property int count: Notifications.all.length
            word: Notifications.silent ? "DND" : "MSG"
            icon: Notifications.silent ? "\uf1f6" : "\uf0f3"
            value: Notifications.silent ? "" : count
            tint: count && !Notifications.silent ? Theme.accent : Theme.accentDim
            onClicked: mouse => {
                if (mouse.button === Qt.LeftButton) Panels.toggle("sidebar");
                else Notifications.silent = !Notifications.silent;
            }
        }
    }
    Component { id: theme; BarItem { word: Theme.light ? "DAY" : "NIGHT"; icon: Theme.light ? "\uf185" : "\uf186"; onClicked: Config.toggleTheme() } }
    Component { id: settings; BarItem { word: "SET"; icon: "\uf013"; tint: Theme.accentDim; onClicked: Panels.settings = true } }
    Component { id: power; BarItem { word: "PWR"; icon: "\uf011"; tint: Theme.accentDim; onClicked: Panels.toggle("session") } }
}
