// Settings: what moves, and how.
import Quickshell
import QtQuick
import QtQuick.Layouts

ColumnLayout {
    id: page
    spacing: 12

    readonly property var looks: ["fade", "zoom", "popin", "slide", "drop", "squash"]
    /// Event -> name, and what sora does without a setting: `on`, `style`.
    readonly property var events: ({
        window_open: { name: "Window opens", on: true, style: "zoom", styles: looks },
        window_close: { name: "Window closes", on: true, style: "zoom", styles: looks },
        window_move: { name: "Tiles move", on: true },
        workspace: { name: "Workspace", on: true, style: "slide", styles: ["slide", "slidevert", "fade", "slidefade", "zoom", "stack"] },
        minimize: { name: "Minimize", on: false, style: "zoom", styles: looks },
        restore: { name: "Restore", on: false, style: "zoom", styles: looks },
        fullscreen: { name: "Fullscreen", on: true },
        floating: { name: "Floating", on: true },
        special: { name: "Special workspace", on: false, style: "slide", styles: looks },
        layer_open: { name: "Menu opens", on: false, style: "slide", styles: looks },
        layer_close: { name: "Menu closes", on: false, style: "slide", styles: looks },
        border: { name: "Border colour", on: false },
        pulse: { name: "Focus bump", on: false, strength: 0.012, strongest: 0.1 },
        dim: { name: "Dim the others", on: false, strength: 0.15, strongest: 0.8 }
    })
    readonly property var curves: ["soft", "smooth", "gentle", "bouncy", "snappy", "ease", "ease-in-out", "expo-out", "overshoot", "linear"]
    /// Those with a length of their own; springs only know a speed.
    readonly property var timed: ["ease", "ease-in", "ease-out", "ease-in-out", "expo-out", "overshoot", "linear"]
    readonly property var own: Config.value("animations.curves", {})
    /// These should feel like one movement.
    readonly property var together: ["window_open", "window_close", "window_move", "fullscreen", "floating", "workspace"]

    property string picked: "window_open"
    readonly property var event: events[picked]
    readonly property string key: "animations." + picked + "."
    // Fullscreen and floating are moves unless they have settings of their own.
    function curve(event) {
        const inherits = (event === "fullscreen" || event === "floating") && !Config.value("animations." + event);
        return Config.value("animations." + (inherits ? "window_move" : event) + ".curve", "smooth");
    }
    // A table turns its event on.
    function runs(event) { return Config.value("animations." + event) ? Config.value("animations." + event + ".enabled", true) : events[event].on; }
    function named(names) { return names.map(name => ({ text: { slidevert: "SLIDE↕", slidefade: "FADE→" }[name] ?? name.toUpperCase(), value: name })); }

    component Curves: Flow {
        id: curves
        property string value: ""
        property var names: []
        signal chosen(string name)
        Layout.fillWidth: true
        spacing: 4
        Repeater {
            model: curves.names
            Box { required property string modelData; implicitHeight: 26; text: modelData.toUpperCase(); on: curves.value === modelData; onClicked: curves.chosen(modelData) }
        }
    }

    Card {
        title: "ALL TOGETHER"
        Setting { name: "Animations"; keys: ["animations.enabled"]; Toggle { key: "animations.enabled" } }
        Setting { name: "Speed"; detail: "Less is calmer"; keys: ["animations.speed"]; Slide { key: "animations.speed"; from: 0.2; to: 3; step: 0.1; fallback: 1; unit: "×" } }
        Setting {
            name: "Feel"
            detail: "Windows and workspaces"
            Curves {
                names: page.curves.slice(0, 5)
                value: page.together.every(event => page.curve(event) === page.curve("window_open")) ? page.curve("window_open") : ""
                onChosen: name => { for (const event of page.together) Config.set("animations." + event + ".curve", name); }
            }
        }
        Setting {
            name: "Try it"
            detail: "A window that comes and goes"
            Box { implicitHeight: 26; text: "OPEN A WINDOW"; onClicked: { sample.active = true; gone.restart(); } }
        }
    }
    Card {
        title: "ONE BY ONE"
        GridLayout {
            Layout.fillWidth: true
            columns: 4
            columnSpacing: 4
            rowSpacing: 4
            Repeater {
                model: Object.keys(page.events)
                Box {
                    required property string modelData
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    implicitHeight: 28
                    padding: 2
                    text: page.events[modelData].name + (Config.changed("animations." + modelData) ? " *" : "")
                    tint: page.runs(modelData) ? Theme.accent : Theme.muted
                    on: page.picked === modelData
                    onClicked: page.picked = modelData
                }
            }
        }
        Setting {
            name: page.event.name
            detail: page.picked.startsWith("layer") ? "Launchers and bars of others too" : ""
            // The whole table.
            keys: ["animations." + page.picked]
            Choice { options: [{ text: "ON", value: true }, { text: "OFF", value: false }]; value: page.runs(page.picked); onChosen: value => Config.set(page.key + "enabled", value) }
        }
        Setting {
            visible: !!page.event.styles
            name: "Style"
            keys: [page.key + "style"]
            Choice { options: page.named(page.event.styles ?? []); value: Config.value(page.key + "style", page.event.style); onChosen: value => Config.set(page.key + "style", value) }
        }
        Setting {
            visible: !!page.event.styles && page.picked !== "workspace" && Config.value(page.key + "style", page.event.style) === "slide"
            name: "From"
            keys: [page.key + "side"]
            Choice { options: page.named(["auto", "top", "bottom", "left", "right"]); value: Config.value(page.key + "side", "auto"); onChosen: value => Config.set(page.key + "side", value) }
        }
        Setting {
            readonly property string style: Config.value(page.key + "style", page.event.style ?? "")
            visible: page.picked !== "workspace" && (style === "zoom" || style === "popin")
            name: "Size at the start"
            detail: "Near 1 is calmer"
            keys: [page.key + "scale"]
            Slide { key: page.key + "scale"; from: 0.3; to: 1; step: 0.01; fallback: parent.parent.style === "popin" ? 0.75 : 0.9; unit: "×" }
        }
        Setting {
            name: "Curve"
            keys: [page.key + "curve"]
            Curves { names: page.curves.concat(Object.keys(page.own)); value: page.curve(page.picked); onChosen: name => Config.set(page.key + "curve", name) }
        }
        Setting {
            readonly property string curve: page.curve(page.picked)
            visible: page.timed.includes(curve) || Array.isArray(page.own[curve])
            name: "Length"
            keys: [page.key + "duration"]
            Slide { key: page.key + "duration"; from: 50; to: 1000; step: 10; fallback: 250; unit: " ms" }
        }
        Setting { name: "Speed"; keys: [page.key + "speed"]; Slide { key: page.key + "speed"; from: 0.2; to: 3; step: 0.1; fallback: 1; unit: "×" } }
        Setting {
            visible: page.event.strength !== undefined
            name: "Strength"
            keys: [page.key + "strength"]
            Slide { key: page.key + "strength"; to: page.event.strongest ?? 1; step: 0.001; fallback: page.event.strength ?? 0 }
        }
    }

    Timer { id: gone; interval: 1600; onTriggered: sample.active = false }
    LazyLoader {
        id: sample
        FloatingWindow {
            title: "sora sample"
            implicitWidth: 520
            implicitHeight: 320
            // One size: it floats.
            minimumSize: Qt.size(520, 320)
            maximumSize: minimumSize
            color: Theme.panel
            Label { anchors.centerIn: parent; text: "sora"; color: Theme.accent; font.pixelSize: 64 }
        }
    }
}
