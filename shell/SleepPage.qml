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
        title: "WHEN IDLE"
        After { name: "Lock"; key: "idle.lock" }
        After { name: "Turn the screen off"; key: "idle.screen_off" }
        After { name: "Screen off when locked"; detail: "Sooner: nobody is looking"; key: "idle.screen_off_locked"; minutes: [0, 0.5, 1, 2, 5] }
        After { name: "Suspend"; key: "idle.suspend"; minutes: [0, 15, 30, 60, 120] }
        Setting { name: "Suspend while plugged in"; keys: ["idle.suspend_on_ac"]; Toggle { key: "idle.suspend_on_ac"; fallback: false } }
        Setting {
            name: "Stay awake"
            detail: "Until switched off"
            Choice { options: [{ text: "ON", value: true }, { text: "OFF", value: false }]; value: Sora.awake; onChosen: value => Sora.call("awake", value ? "on" : "off") }
        }
    }
}
