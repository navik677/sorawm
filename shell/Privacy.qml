// Who uses the microphone or a camera, or sees the screen, as PipeWire knows it.
// A program that opens /dev/video0 itself is not seen.
pragma Singleton
import Quickshell
import Quickshell.Services.Pipewire
import QtQuick

Singleton {
    id: privacy
    readonly property var kinds: ({
        microphone: { word: "MIC", icon: "\uf130", text: "Microphone" },
        camera: { word: "CAM", icon: "\uf03d", text: "Camera" },
        screen: { word: "SCREEN", icon: "\uf108", text: "Screen" }
    })
    /// { kind, who } for every connection.
    readonly property var connections: {
        const found = [];
        for (const group of Pipewire.linkGroups.values) {
            const from = group.source, to = group.target;
            if (!from || !to) continue;
            const program = to.description || to.nickname || to.name;
            if ((from.type & PwNodeType.VideoSource) === PwNodeType.VideoSource)
                found.push({ kind: /portal|xdph|screen|mutter|kwin/i.test(from.name) ? "screen" : "camera", who: program });
            // What the speakers play is recorded from the sink: no secret of the room.
            else if (from.audio && !from.isSink && !from.isStream && to.isStream) found.push({ kind: "microphone", who: program });
        }
        return found;
    }
    readonly property var used: Object.keys(kinds).filter(kind => connections.some(connection => connection.kind === kind))
        .map(kind => Object.assign({ who: connections.filter(connection => connection.kind === kind).map(connection => connection.who).filter((who, at, all) => all.indexOf(who) === at).join(", ") }, kinds[kind]))
    function tell() {
        System.tell("In use", used.map(use => use.text + ": " + use.who).join("\n"));
    }
}
