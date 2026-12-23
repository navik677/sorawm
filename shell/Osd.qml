// On-screen display: a short popup for volume, microphone, brightness, keyboard
// layout, Caps Lock, audio output, network, charger, battery and media changes.
// It follows the system, not the keys, so changes made elsewhere show up too.
import Quickshell
import Quickshell.Services.Mpris
import Quickshell.Services.Pipewire
import Quickshell.Wayland
import QtQuick

Scope {
    id: osd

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
        // The sidebar shows the same sliders.
        if (!armed || level >= 0 && Panels.current === "sidebar") return;
        osd.label = label;
        osd.text = text;
        osd.level = level === undefined ? -1 : level;
        osd.warn = !!warn;
        osd.shown = true;
        hide.restart();
    }

    Timer { id: hide; interval: osd.timeout; onTriggered: osd.shown = false }
    Timer { interval: 2500; running: true; onTriggered: osd.armed = true }

    // ---- Keyboard
    Connections {
        target: Sora
        function onKeyboardChanged() { osd.show("LANG", Sora.keyboardName); }
        function onCapsChanged() { osd.show("CAPS", Sora.caps ? "Caps Lock on" : "Caps Lock off", -1, Sora.caps); }
    }

    // ---- Sound
    readonly property PwNode sink: System.sink
    readonly property PwNode source: System.source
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

    // ---- Brightness
    Connections {
        target: System
        function onBrightnessChanged() { osd.show("BRI", Math.round(System.brightness * 100) + "%", System.brightness); }
    }

    // ---- Power
    readonly property bool onBattery: !System.charging
    readonly property int charge: System.charge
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

    /// Percent at which the computer suspends before the battery is empty; 0: never.
    readonly property int empty: Math.max(0, Math.min(20, Theme.number("shell", "battery_suspend", 3)))
    readonly property bool dying: armed && onBattery && charge >= 0 && charge <= empty
    onDyingChanged: if (dying) Quickshell.execDetached(["notify-send", "-a", "sora", "-u", "critical", "Battery empty", "Suspending in a minute. Plug in the charger."])
    // Runs on after waking up: a minute to find the charger, then again.
    Timer { interval: 60000; repeat: true; running: osd.dying; onTriggered: Quickshell.execDetached(["systemctl", "suspend"]) }

    // ---- Network
    readonly property string network: System.network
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
        visible: osd.shown || rise.value > 0
        anchors { bottom: Look.osd === "bottom"; top: Look.osd === "top" }
        margins { bottom: 74; top: 74 }
        // Fixed: only the box changes its width.
        implicitWidth: 640
        implicitHeight: box.height + 16
        color: "transparent"
        exclusionMode: ExclusionMode.Ignore
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.namespace: "sora-shell-osd"
        WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
        // Clicks go through to the window below.
        mask: Region {}

        Spring { id: rise; target: osd.shown ? 1 : 0; settle: Motion.leave }
        Spring { id: wide; target: row.implicitWidth + 32; settle: Motion.leave; precision: 0.3; still: rise.value === 0 }
        Spring { id: filled; target: Math.max(0, Math.min(1, osd.level)); settle: Motion.quick; still: rise.value === 0 }

        Rectangle {
            id: box
            anchors.horizontalCenter: parent.horizontalCenter
            y: 16 * (1 - rise.value)
            width: wide.value
            clip: true
            height: 44
            radius: Theme.radius
            color: Theme.panel
            border { width: 1; color: osd.warn ? Theme.alert : Theme.outline }
            opacity: rise.value

            Row {
                id: row
                anchors.centerIn: parent
                spacing: 14
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: osd.label
                    color: osd.warn ? Theme.alert : Theme.accent
                    font { family: Theme.font; pixelSize: 14; bold: true }
                }
                Rectangle {
                    visible: osd.level >= 0
                    anchors.verticalCenter: parent.verticalCenter
                    width: 180
                    height: 6
                    radius: Math.min(Theme.radius, 3)
                    color: Theme.outline
                    Rectangle {
                        width: parent.width * filled.value
                        height: parent.height
                        radius: parent.radius
                        color: osd.warn ? Theme.alert : Theme.accent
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
                    color: Theme.foreground
                    font { family: Theme.font; pixelSize: 14 }
                }
            }
        }
    }
}
