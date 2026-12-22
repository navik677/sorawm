// Volume of every program that makes a sound, and which device it goes to.
import Quickshell
import Quickshell.Services.Pipewire
import QtQuick
import QtQuick.Layouts

ColumnLayout {
    id: mixer
    spacing: 8

    readonly property var nodes: Pipewire.nodes.values.filter(node => node.audio)
    readonly property var outputs: nodes.filter(node => node.isSink && !node.isStream)
    readonly property var inputs: nodes.filter(node => !node.isSink && !node.isStream)
    readonly property var programs: nodes.filter(node => node.isSink && node.isStream)
    // Volumes are known only for nodes somebody holds on to.
    PwObjectTracker { objects: mixer.programs }

    function called(node) { return node.description || node.nickname || node.name; }

    component Title: Label { Layout.topMargin: 4; color: Theme.muted; font.pixelSize: 11 }
    component Devices: ColumnLayout {
        id: devices
        property var list: []
        property PwNode current: null
        signal chosen(PwNode node)
        Layout.fillWidth: true
        spacing: 4
        Repeater {
            model: ScriptModel { values: devices.list }
            Box {
                required property PwNode modelData
                Layout.fillWidth: true
                implicitHeight: 26
                text: mixer.called(modelData)
                on: devices.current === modelData
                tint: on ? Theme.accent : Theme.accentDim
                onClicked: devices.chosen(modelData)
            }
        }
    }

    Title { text: "PROGRAMS" }
    Label { visible: mixer.programs.length === 0; text: "Nothing makes a sound"; color: Theme.muted; font.bold: false }
    Repeater {
        model: ScriptModel { values: mixer.programs }
        ColumnLayout {
            id: program
            required property PwNode modelData
            readonly property var audio: modelData.ready ? modelData.audio : null
            readonly property string app: modelData.properties["application.name"] ?? mixer.called(modelData)
            readonly property string what: modelData.properties["media.name"] ?? ""
            Layout.fillWidth: true
            spacing: 2
            Label { Layout.fillWidth: true; text: program.app + (program.what && program.what !== program.app ? "  " + program.what : ""); font.pixelSize: 12 }
            Meter {
                name: program.audio?.muted ? "OFF" : "VOL"
                interactive: !!program.audio
                value: program.audio?.volume ?? 0
                warn: program.audio?.muted ?? false
                onMoved: value => System.setVolume(program.audio, value)
                onNameClicked: program.audio.muted = !program.audio.muted
            }
        }
    }
    Title { visible: mixer.outputs.length > 0; text: "OUTPUT" }
    Devices { list: mixer.outputs; current: Pipewire.defaultAudioSink; onChosen: node => Pipewire.preferredDefaultAudioSink = node }
    Title { visible: mixer.inputs.length > 0; text: "INPUT" }
    Devices { list: mixer.inputs; current: Pipewire.defaultAudioSource; onChosen: node => Pipewire.preferredDefaultAudioSource = node }
}
