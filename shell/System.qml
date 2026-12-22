// Load, memory, disk, temperature, brightness, battery, sound and network.
pragma Singleton
import Quickshell
import Quickshell.Io
import Quickshell.Bluetooth
import Quickshell.Networking
import Quickshell.Services.Pipewire
import Quickshell.Services.UPower
import QtQuick

Singleton {
    id: system

    property int cpu: 0
    property real memoryUsed: 0
    property real memoryTotal: 0
    property int disk: -1
    property int temperature: -1
    /// 0..1, negative without a backlight.
    property real brightness: -1
    property int uptime: 0
    /// Average number of running programs in the last minute.
    property real load: 0
    /// Bytes per second through real network devices: a VPN would count twice.
    property real received: 0
    property real sent: 0
    /// The last `span` measurements, one every two seconds.
    readonly property int span: 60
    property var cpuHistory: []
    property var receivedHistory: []
    property var sentHistory: []
    property var traffic: null
    function remember(series, value) { return series.concat(value).slice(-span); }
    function size(bytes) {
        const units = ["B", "K", "M", "G", "T"];
        let i = 0;
        while (bytes >= 1000 && i < units.length - 1) { bytes /= 1024; i++; }
        return (i && bytes < 10 ? bytes.toFixed(1) : Math.round(bytes)) + units[i];
    }
    property real lastTotal: 0
    property real lastIdle: 0

    readonly property UPowerDevice battery: UPower.displayDevice
    readonly property int charge: battery && battery.ready && battery.isLaptopBattery ? Math.round(battery.percentage * 100) : -1
    readonly property bool charging: !UPower.onBattery

    readonly property PwNode sink: Pipewire.defaultAudioSink
    readonly property PwNode source: Pipewire.defaultAudioSource
    readonly property PwNodeAudio output: sink && sink.ready ? sink.audio : null
    readonly property PwNodeAudio input: source && source.ready ? source.audio : null
    PwObjectTracker { objects: [system.sink, system.source].filter(node => node) }

    readonly property var wifi: Networking.devices.values.find(device => device.type === DeviceType.Wifi) ?? null
    readonly property string network: {
        for (const device of Networking.devices.values)
            for (const network of device.networks ? device.networks.values : [])
                if (network.connected) return network.name;
        return Networking.devices.values.some(device => device.type === DeviceType.Wired && device.connected) ? "LAN" : "";
    }

    function setVolume(audio, value) {
        if (!audio) return;
        audio.muted = false;
        audio.volume = Math.max(0, Math.min(1, value));
    }
    function setBrightness(value) {
        if (brightness < 0) return;
        // The panel must not go dark completely.
        brightness = Math.max(0.01, Math.min(1, value));
        dim.restart();
    }
    // A slider moves faster than brightnessctl starts.
    Timer {
        id: dim
        interval: 40
        onTriggered: Quickshell.execDetached(["brightnessctl", "-q", "set", Math.round(system.brightness * 100) + "%"])
    }

    /// Wi-Fi and Bluetooth off together; back to what was on before.
    readonly property var adapter: Bluetooth.defaultAdapter
    readonly property bool airplane: (!!wifi || !!adapter) && !(wifi && Networking.wifiEnabled) && !(adapter?.enabled ?? false)
    property var radios: ({ wifi: true, bluetooth: false })
    function setAirplane(on) {
        if (on) radios = { wifi: Networking.wifiEnabled, bluetooth: adapter?.enabled ?? false };
        // Nothing was on before: Wi-Fi is what people want back.
        const nothing = !radios.wifi && !radios.bluetooth;
        if (wifi) Networking.wifiEnabled = !on && (radios.wifi || nothing);
        if (adapter) adapter.enabled = !on && radios.bluetooth;
    }

    readonly property string profile: PowerProfile.toString(PowerProfiles.profile)
    function nextProfile() {
        const all = [PowerProfile.PowerSaver, PowerProfile.Balanced].concat(PowerProfiles.hasPerformanceProfile ? [PowerProfile.Performance] : []);
        PowerProfiles.profile = all[(all.indexOf(PowerProfiles.profile) + 1) % all.length];
    }

    Process {
        id: stats
        command: ["sh", "-c", `
awk '/^cpu /{print "total=" $2+$3+$4+$5+$6+$7+$8; print "idle=" $5+$6; exit}' /proc/stat
awk '/^MemTotal:/{print "memtotal=" $2} /^MemAvailable:/{print "memfree=" $2}' /proc/meminfo
awk '{print "uptime=" $1}' /proc/uptime
awk '{print "load=" $1}' /proc/loadavg
rx=0; tx=0; for d in /sys/class/net/*; do [ -e "$d/device" ] || continue
rx=$((rx + $(cat "$d/statistics/rx_bytes"))); tx=$((tx + $(cat "$d/statistics/tx_bytes"))); done
echo "rx=$rx"; echo "tx=$tx"
df -P / | awk 'NR==2{print "disk=" $5+0}'
for h in /sys/class/hwmon/*; do case $(cat "$h/name") in
coretemp|k10temp|zenpower|cpu_thermal) echo "temp=$(cat "$h/temp1_input")"; break;; esac; done 2>/dev/null`]
        stdout: StdioCollector {
            onStreamFinished: {
                const n = {};
                for (const line of text.trim().split("\n")) {
                    const i = line.indexOf("=");
                    n[line.slice(0, i)] = Number(line.slice(i + 1));
                }
                const total = n.total - system.lastTotal, idle = n.idle - system.lastIdle;
                if (system.lastTotal > 0 && total > 0) system.cpu = Math.max(0, Math.round((1 - idle / total) * 100));
                if (system.lastTotal > 0) system.cpuHistory = system.remember(system.cpuHistory, system.cpu);
                const now = Date.now(), before = system.traffic;
                if (before && now > before.time) {
                    // The counters start again with the device.
                    system.received = Math.max(0, n.rx - before.rx) / (now - before.time) * 1000;
                    system.sent = Math.max(0, n.tx - before.tx) / (now - before.time) * 1000;
                    system.receivedHistory = system.remember(system.receivedHistory, system.received);
                    system.sentHistory = system.remember(system.sentHistory, system.sent);
                }
                system.traffic = { rx: n.rx, tx: n.tx, time: now };
                system.uptime = n.uptime;
                system.load = n.load;
                system.lastTotal = n.total;
                system.lastIdle = n.idle;
                system.memoryTotal = n.memtotal / 1048576;
                system.memoryUsed = (n.memtotal - n.memfree) / 1048576;
                system.disk = n.disk ?? -1;
                system.temperature = n.temp ? Math.round(n.temp / 1000) : -1;
            }
        }
    }
    Timer { interval: 2000; running: true; repeat: true; triggeredOnStart: true; onTriggered: stats.running = true }

    // The kernel announces every change of the brightness.
    Process {
        id: backlight
        command: ["udevadm", "monitor", "--kernel", "--subsystem-match=backlight"]
        running: true
        stdout: SplitParser { onRead: line => { if (/ change /.test(line)) level.running = true; } }
        onExited: backlightRestart.restart()
    }
    Timer { id: backlightRestart; interval: 10000; onTriggered: backlight.running = true }
    Process {
        id: level
        running: true
        command: ["sh", "-c", "for b in /sys/class/backlight/*; do [ -r $b/brightness ] && echo $(cat $b/brightness) $(cat $b/max_brightness); break; done"]
        stdout: StdioCollector {
            onStreamFinished: {
                const [now, max] = text.trim().split(" ").map(Number);
                if (max > 0 && !dim.running) system.brightness = now / max;
            }
        }
    }
}
