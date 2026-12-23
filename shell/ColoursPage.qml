// Settings: single colours and the font.
import Quickshell
import Quickshell.Io
import QtQuick
import QtQuick.Layouts

ColumnLayout {
    id: page
    spacing: 12
    /// Name in the configuration -> name in Theme.
    readonly property var names: ({
        accent: "accent", accent_dim: "accentDim", foreground: "foreground", muted: "muted",
        background: "background", surface: "surface", outline: "outline", alert: "alert"
    })
    property string picked: "accent"
    readonly property string key: "palette." + Sora.scheme + "." + picked
    readonly property color current: Theme[names[picked]]
    /// Hue, saturation and lightness while they are being changed.
    property var mixing: null
    readonly property var hsl: mixing ?? [Math.max(0, Math.round(current.hslHue * 360)), Math.round(current.hslSaturation * 100), Math.round(current.hslLightness * 100)]
    readonly property color mixed: mixing ? Qt.hsla(mixing[0] / 360, mixing[1] / 100, mixing[2] / 100, 1) : current
    onKeyChanged: { write.stop(); mixing = null; }

    function hex(colour) { return "#" + [colour.r, colour.g, colour.b].map(part => Math.round(part * 255).toString(16).padStart(2, "0")).join(""); }
    function mix(index, value) {
        const next = hsl.slice();
        next[index] = value;
        mixing = next;
        settle.stop();
        write.restart();
    }
    // Every change colours all programs anew: not for each pixel of the way.
    Timer { id: write; interval: 200; onTriggered: { Config.set(page.key, page.hex(page.mixed)); settle.restart(); } }
    Timer { id: settle; interval: 2500; onTriggered: page.mixing = null }

    Card {
        title: "COLOURS WHILE IT IS " + Sora.scheme.toUpperCase()
        Label { Layout.fillWidth: true; wrapMode: Text.Wrap; text: "What is not changed here comes from the preset or the wallpaper. Light and dark have their own colours."; color: Theme.muted; font { pixelSize: 11; bold: false } }
        GridLayout {
            Layout.fillWidth: true
            columns: 4
            columnSpacing: 8
            rowSpacing: 8
            Repeater {
                model: Object.keys(page.names)
                Rectangle {
                    id: swatch
                    required property string modelData
                    readonly property bool chosen: page.picked === modelData
                    readonly property color shown: chosen ? page.mixed : Theme[page.names[modelData]]
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    implicitHeight: 44
                    radius: Theme.radius
                    color: shown
                    border { width: chosen ? 3 : 1; color: chosen ? Theme.foreground : Theme.outline }
                    Label { anchors.centerIn: parent; text: swatch.modelData.replace("_", " ").toUpperCase() + (Config.changed("palette." + Sora.scheme + "." + swatch.modelData) ? " *" : ""); color: swatch.shown.hslLightness > 0.5 ? "black" : "white"; font.pixelSize: 11 }
                    MouseArea { anchors.fill: parent; onClicked: page.picked = swatch.modelData }
                }
            }
        }
        Setting { name: "Hue"; Slide { value: page.hsl[0]; to: 359; unit: "°"; onMoved: number => page.mix(0, number) } }
        Setting { name: "Saturation"; Slide { value: page.hsl[1]; unit: "%"; onMoved: number => page.mix(1, number) } }
        Setting { name: "Lightness"; Slide { value: page.hsl[2]; unit: "%"; onMoved: number => page.mix(2, number) } }
        Setting {
            name: page.picked.replace("_", " ")
            keys: [page.key]
            Field { Layout.maximumWidth: 120; value: page.hex(page.mixed); pattern: /^#[0-9a-fA-F]{6}$/; onAccepted: text => { page.mixing = null; Config.set(page.key, text.toLowerCase()); } }
            Item { Layout.fillWidth: true }
            Box { implicitHeight: 26; text: "ALL FROM THE WALLPAPER"; onClicked: { page.mixing = null; Config.unset("palette." + Sora.scheme); } }
        }
    }
    Card {
        id: others
        title: "OTHER PROGRAMS WITH THESE COLOURS"
        /// [name, on, installed]
        property var list: []
        function ask(...change) {
            if (apps.running) return;
            apps.command = [Quickshell.env("SORA_WALLPAPER") || "sora-wallpaper", "apps"].concat(change);
            apps.running = true;
        }
        Component.onCompleted: ask()
        Process {
            id: apps
            stdout: StdioCollector { onStreamFinished: if (text) others.list = text.trim().split("\n").map(line => line.split(" ")).filter(([, state]) => state !== "missing") }
            stderr: StdioCollector { id: refused }
            onExited: code => Config.problem = code ? refused.text.trim() : ""
        }
        Flow {
            Layout.fillWidth: true
            spacing: 6
            Repeater {
                model: others.list
                Box { required property var modelData; implicitHeight: 28; text: modelData[0].toUpperCase(); on: modelData[1] === "on"; onClicked: others.ask(on ? "off" : "on", modelData[0]) }
            }
        }
        Label { Layout.fillWidth: true; wrapMode: Text.Wrap; maximumLineCount: 4; text: "Adds one line to the configuration of the program; the old file is kept as .before-sora. GTK and Qt programs change when they start anew."; color: Theme.muted; font { pixelSize: 11; bold: false } }
    }
    Card {
        title: "FONT"
        Setting { name: Theme.font; detail: "Bar, panels and this window"; keys: ["shell.font"]; Field { id: search; hint: "Search" } Box { implicitHeight: 28; text: all.on ? "ALL" : "MONOSPACED"; onClicked: all.on = !all.on } }
        QtObject { id: all; property bool on: false }
        Flow {
            Layout.fillWidth: true
            spacing: 6
            Repeater {
                model: Qt.fontFamilies().filter(name => (all.on || /mono|code|nerd|term|hack|consol|courier/i.test(name)) && name.toLowerCase().includes(search.text.trim().toLowerCase())).slice(0, 40)
                Box { required property string modelData; implicitHeight: 26; text: modelData; label.font.family: modelData; label.font.bold: false; on: Theme.font === modelData; onClicked: Config.set("shell.font", modelData) }
            }
        }
    }
}
