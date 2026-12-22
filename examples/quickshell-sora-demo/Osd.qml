// On-screen display: a short popup for volume, microphone, brightness, keyboard
// layout, Caps Lock, audio output, network, charger, battery and media changes.
// It follows the system, not the keys, so changes made elsewhere show up too.
import Quickshell
import Quickshell.Io
import Quickshell.Networking
import Quickshell.Services.Mpris
import Quickshell.Services.Pipewire
import Quickshell.Services.UPower
import Quickshell.Wayland
import QtQuick

Scope {
    id: osd

    property color background: "#f01d2021"
    property color frame: "#504945"
    property color foreground: "#ebdbb2"
    property color accent: "#fabd2f"
    property color alert: "#fb4934"
    property int radius: 8
    property string font: "JetBrains Mono, Iosevka, monospace"
    property int timeout: 1400

    property string label: ""
    property string text: ""
    /// 0..1 draws a level bar, a negative value none.
    property real level: -1
    property bool warn: false
    property bool shown: false
    /// Services report their initial state as changes; ignore those.
    property bool armed: false

    function show(label, text, level, warn) {
        if (!armed) return;
        osd.label = label;
        osd.text = text;
        osd.level = level === undefined ? -1 : level;
        osd.warn = !!warn;
        osd.shown = true;
        hide.restart();
    }

    Timer { id: hide; interval: osd.timeout; onTriggered: osd.shown = false }
    Timer { interval: 2500; running: true; onTriggered: osd.armed = true }

    // ---- Keyboard: call this with every line of `sora-cli subscribe`.
    property string layout: ""
    property bool caps: false

    function handleLine(line) {
        const m = String(line).match(/^keyboard layout=(\S+) index=\d+ caps=(on|off) name=(.*)$/);
        if (!m) return;
        const caps = m[2] === "on";
        if (layout && m[1] !== layout) show("LANG", m[3]);
        else if (layout && caps !== osd.caps) show("CAPS", caps ? "Caps Lock on" : "Caps Lock off", -1, caps);
        layout = m[1];
        osd.caps = caps;
    }

    // ---- Sound
    readonly property PwNode sink: Pipewire.defaultAudioSink
    readonly property PwNode source: Pipewire.defaultAudioSource
    PwObjectTracker { objects: [osd.sink, osd.source].filter(node => node) }
    // A new default device first reports its own volume.
    Timer { id: settle; interval: 500 }
    onSinkChanged: {
        settle.restart();
        if (sink) show("OUT", sink.description || sink.nickname || sink.name);
    }
    onSourceChanged: settle.restart()

    function showAudio(label, node) {
        if (settle.running || !node || !node.ready || !node.audio) return;
        const volume = node.audio.volume;
        show(label, node.audio.muted ? "muted" : Math.round(volume * 100) + "%", volume, node.audio.muted);
    }
    Connections {
        target: osd.sink ? osd.sink.audio : null
        function onVolumesChanged() { osd.showAudio("VOL", osd.sink); }
        function onMutedChanged() { osd.showAudio("VOL", osd.sink); }
    }
    Connections {
        target: osd.source ? osd.source.audio : null
        // Calls adjust the microphone gain all the time: report mute only.
        function onMutedChanged() { osd.showAudio("MIC", osd.source); }
    }

    // ---- Brightness: the kernel announces every change.
    Process {
        id: backlight
        command: ["udevadm", "monitor", "--kernel", "--subsystem-match=backlight"]
        running: true
        stdout: SplitParser { onRead: line => { if (/ change /.test(line)) brightness.running = true; } }
        onExited: backlightRestart.restart()
    }
    Timer { id: backlightRestart; interval: 10000; onTriggered: backlight.running = true }
    Process {
        id: brightness
        command: ["sh", "-c", "for b in /sys/class/backlight/*; do echo $(cat $b/brightness) $(cat $b/max_brightness); break; done"]
        stdout: StdioCollector {
            onStreamFinished: {
                const [now, max] = text.trim().split(" ").map(Number);
                if (max > 0) osd.show("BRI", Math.round(now / max * 100) + "%", now / max);
            }
        }
    }

    // ---- Power
    readonly property UPowerDevice battery: UPower.displayDevice
    readonly property bool onBattery: UPower.onBattery
    readonly property int charge: battery && battery.ready && battery.isLaptopBattery ? Math.round(battery.percentage * 100) : -1
    /// Lowest warning already given; charging resets it.
    property int warned: 100
    onOnBatteryChanged: {
        if (!onBattery) warned = 100;
        if (charge >= 0) show("PWR", (onBattery ? "On battery " : "Charger connected ") + charge + "%", charge / 100);
        checkBattery();
    }
    onChargeChanged: checkBattery()
    onArmedChanged: checkBattery()

    function checkBattery() {
        if (!armed || !onBattery || charge < 0) return;
        const step = [5, 10, 20].find(limit => charge <= limit);
        if (step === undefined || step >= warned) return;
        warned = step;
        // A notification stays until it is seen, unlike the popup.
        Quickshell.execDetached(["notify-send", "-a", "sora", "-u", step <= 10 ? "critical" : "normal",
            "Battery low", charge + "% left"]);
    }

    // ---- Network
    readonly property string network: {
        for (const device of Networking.devices.values)
            for (const network of device.networks ? device.networks.values : [])
                if (network.connected) return network.name;
        return "";
    }
    // Roaming drops the network for a moment.
    onNetworkChanged: networkSettle.restart()
    property string lastNetwork: ""
    Timer {
        id: networkSettle
        interval: 1500
        onTriggered: {
            if (osd.network === osd.lastNetwork) return;
            osd.show("NET", osd.network || "Disconnected", -1, !osd.network);
            osd.lastNetwork = osd.network;
        }
    }

    // ---- Media
    readonly property MprisPlayer player: Mpris.players.values.find(player => player.isPlaying) || null
    readonly property string track: player && player.trackTitle
        ? player.trackTitle + (player.trackArtist ? " - " + player.trackArtist : "") : ""
    property string lastTrack: ""
    onTrackChanged: {
        // Pausing and resuming is no news.
        if (!track || track === lastTrack) return;
        lastTrack = track;
        show("PLAY", track);
    }

    PanelWindow {
        visible: osd.shown || box.opacity > 0
        anchors.bottom: true
        margins.bottom: 90
        implicitWidth: box.width
        implicitHeight: box.height
        color: "transparent"
        exclusionMode: ExclusionMode.Ignore
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.namespace: "sora-osd"
        WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
        // Clicks go through to the window below.
        mask: Region {}

        Rectangle {
            id: box
            width: row.implicitWidth + 32
            height: 44
            radius: osd.radius
            color: osd.background
            border { width: 1; color: osd.warn ? osd.alert : osd.frame }
            opacity: osd.shown ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }

            Row {
                id: row
                anchors.centerIn: parent
                spacing: 14
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: osd.label
                    color: osd.warn ? osd.alert : osd.accent
                    font { family: osd.font; pixelSize: 14; bold: true }
                }
                Rectangle {
                    visible: osd.level >= 0
                    anchors.verticalCenter: parent.verticalCenter
                    width: 180
                    height: 6
                    radius: Math.min(osd.radius, 3)
                    color: osd.frame
                    Rectangle {
                        width: parent.width * Math.max(0, Math.min(1, osd.level))
                        height: parent.height
                        radius: parent.radius
                        color: osd.warn ? osd.alert : osd.accent
                        Behavior on width { NumberAnimation { duration: 90; easing.type: Easing.OutCubic } }
                    }
                }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    // Keeps the popup from resizing while the level changes.
                    width: osd.level >= 0 ? Math.max(48, implicitWidth) : Math.min(420, implicitWidth)
                    horizontalAlignment: osd.level >= 0 ? Text.AlignRight : Text.AlignLeft
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: osd.text
                    color: osd.foreground
                    font { family: osd.font; pixelSize: 14 }
                }
            }
        }
    }
}
