// Settings: display, touchpad, mouse, touch screen.
import QtQuick
import QtQuick.Layouts

ColumnLayout {
    id: page
    spacing: 12
    readonly property string monitor: "monitor." + Config.output.name + "."
    /// The key of a display is part of a path.
    readonly property bool known: /^[\w-]+$/.test(Config.output.name)

    Card {
        title: "DISPLAY " + Config.output.name + "  " + Config.output.size
        Setting {
            visible: Sora.outputs.length > 1
            name: "Display"
            detail: "From left to right"
            Choice {
                options: Sora.outputs.map(output => ({ text: output.name, value: output.name }))
                value: Config.output.name
                onChosen: value => Config.display = value
            }
        }
        Setting {
            readonly property int at: Sora.outputs.findIndex(output => output.name === Config.output.name)
            id: place
            visible: page.known && Sora.outputs.length > 1
            name: "Place"
            detail: "The pointer goes from one to the next"
            keys: Sora.outputs.map(output => "monitor." + output.name + ".x")
            Choice {
                options: [{ text: "← LEFT", value: -1 }, { text: "RIGHT →", value: 1 }]
                onChosen: way => {
                    const order = Sora.outputs.slice(), to = place.at + way;
                    if (place.at < 0 || to < 0 || to >= order.length) return;
                    order.splice(to, 0, order.splice(place.at, 1)[0]);
                    let x = 0;
                    for (const output of order) {
                        Config.set("monitor." + output.name + ".x", x);
                        Config.set("monitor." + output.name + ".y", 0);
                        x += output.width;
                    }
                }
            }
        }
        Setting {
            visible: page.known
            name: "Refresh rate"
            detail: Config.output.rates.length > 1 ? "Changes at once" : "The only one it has"
            keys: [page.monitor + "refresh"]
            Choice {
                // 59.94 and 60 Hz look the same here; the faster one will do.
                options: Config.output.rates.filter((rate, index, all) => Math.round(all[index + 1] ?? 0) !== Math.round(rate)).slice(-5).map(rate => ({ text: Math.round(rate) + " HZ", value: Math.round(rate) }))
                value: Math.round(Config.output.refresh)
                onChosen: value => Config.set(page.monitor + "refresh", value)
            }
        }
        Setting {
            visible: page.known
            name: "Scale"
            keys: [page.monitor + "scale"]
            Choice {
                options: [1, 1.25, 1.5, 1.75, 2].map(scale => ({ text: scale + "×", value: scale }))
                value: Config.output.scale
                onChosen: value => Config.set(page.monitor + "scale", value)
            }
        }
    }
    Card {
        title: "TOUCHPAD"
        Setting { name: "Speed"; keys: ["input.touchpad.accel"]; Slide { key: "input.touchpad.accel"; from: 0.2; to: 3; step: 0.1; fallback: 1; unit: "×" } }
        Setting { name: "Natural scrolling"; detail: "The page follows the fingers"; keys: ["input.touchpad.natural_scroll"]; Toggle { key: "input.touchpad.natural_scroll" } }
        Setting { name: "Tap to click"; keys: ["input.touchpad.tap_to_click"]; Toggle { key: "input.touchpad.tap_to_click" } }
        Setting { name: "Gestures"; detail: "Swipe: workspaces, up: overview, pinch: launcher"; keys: ["input.touchpad.gestures"]; Toggle { key: "input.touchpad.gestures" } }
        Setting {
            name: "Fingers for a swipe"
            keys: ["input.touchpad.swipe_fingers"]
            Choice { options: [{ text: "3", value: 3 }, { text: "4", value: 4 }]; value: Config.value("input.touchpad.swipe_fingers", 3); onChosen: value => Config.set("input.touchpad.swipe_fingers", value) }
        }
    }
    Card {
        title: "MOUSE"
        Setting { name: "Speed"; keys: ["input.mouse.accel"]; Slide { key: "input.mouse.accel"; from: 0.2; to: 3; step: 0.1; fallback: 1; unit: "×" } }
        Setting { name: "Natural scrolling"; keys: ["input.mouse.natural_scroll"]; Toggle { key: "input.mouse.natural_scroll"; fallback: false } }
        Setting { name: "Focus follows the mouse"; keys: ["input.mouse.focus_follows_mouse"]; Toggle { key: "input.mouse.focus_follows_mouse" } }
    }
    Card {
        title: "TOUCH SCREEN"
        Setting { name: "Touch"; detail: "Does nothing without a touch screen"; keys: ["input.touch.enabled"]; Toggle { key: "input.touch.enabled" } }
    }
}
