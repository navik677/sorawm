// Settings: what happens while nobody uses the computer.
import QtQuick
import QtQuick.Layouts

ColumnLayout {
    spacing: 12
    component After: Setting {
        id: after
        required property string key
        property var minutes: [0, 5, 10, 15, 30]
        keys: [key]
        Choice {
            options: after.minutes.map(minutes => ({ text: !minutes ? "NEVER" : minutes < 1 ? minutes * 60 + " S" : minutes + " MIN", value: minutes * 60 }))
            value: Config.value(after.key, 0)
            onChosen: value => Config.set(after.key, value)
        }
    }
    Card {
        title: "NIGHT LIGHT"
        Setting {
            name: "Warm colours"
            keys: ["night_light.mode"]
            Choice {
                options: ["off", "on", "auto"].map(mode => ({ text: mode.toUpperCase(), value: mode }))
                value: Config.value("night_light.mode", "off")
                onChosen: value => { Config.set("night_light.mode", value); Sora.call("nightlight", value); }
            }
        }
        Setting { name: "Temperature"; detail: "Less is warmer"; keys: ["night_light.temperature"]; Slide { key: "night_light.temperature"; from: 1800; to: 6000; step: 100; fallback: 4000; unit: " K" } }
        Setting {
            name: "From, to"
            detail: "With AUTO"
            keys: ["night_light.from", "night_light.to"]
            component Time: Field { pattern: /^([01]?\d|2[0-3]):[0-5]\d$/; onAccepted: text => Config.set(key, text); required property string key }
            Time { key: "night_light.from"; value: Config.value(key, "21:00") }
            Time { key: "night_light.to"; value: Config.value(key, "7:00") }
        }
    }
    Card {
        title: "WHEN IDLE"
        After { name: "Lock"; key: "idle.lock" }
        After { name: "Turn the screen off"; key: "idle.screen_off" }
        After { name: "Screen off when locked"; detail: "Sooner: nobody is looking"; key: "idle.screen_off_locked"; minutes: [0, 0.5, 1, 2, 5] }
        After { name: "Suspend"; key: "idle.suspend"; minutes: [0, 15, 30, 60, 120] }
        Setting { name: "Suspend while plugged in"; keys: ["idle.suspend_on_ac"]; Toggle { key: "idle.suspend_on_ac"; fallback: false } }
        Setting {
            name: "Battery empty"
            detail: "Suspends at this charge"
            keys: ["shell.battery_suspend"]
            Choice { options: [{ text: "NEVER", value: 0 }].concat([3, 5, 10].map(percent => ({ text: percent + " %", value: percent }))); value: Config.value("shell.battery_suspend", 3); onChosen: value => Config.set("shell.battery_suspend", value) }
        }
        Setting {
            name: "Stay awake"
            detail: "Until switched off"
            Choice { options: [{ text: "ON", value: true }, { text: "OFF", value: false }]; value: Sora.awake; onChosen: value => Sora.call("awake", value ? "on" : "off") }
        }
    }
}
