// Settings: light and dark, wallpaper, windows.
import Quickshell
import QtQuick
import QtQuick.Layouts

ColumnLayout {
    id: page
    spacing: 12
    readonly property var time: /^([01]?\d|2[0-3]):[0-5]\d$/
    function file(path) { return path ? path.slice(path.lastIndexOf("/") + 1) : ""; }

    Card {
        title: "LIGHT AND DARK"
        Setting {
            name: "Theme"
            detail: "Also GTK, Qt and browsers"
            keys: ["appearance.theme_mode"]
            Choice {
                options: ["light", "dark", "auto"].map(mode => ({ text: mode.toUpperCase(), value: mode }))
                value: Config.value("appearance.theme_mode")
                onChosen: value => Config.set("appearance.theme_mode", value)
            }
        }
        Setting {
            visible: Config.value("appearance.theme_mode") === "auto"
            name: "Light from, dark from"
            keys: ["appearance.day_start", "appearance.night_start"]
            Field { Layout.maximumWidth: 90; value: Config.value("appearance.day_start", "08:00"); pattern: page.time; onAccepted: text => Config.set("appearance.day_start", text) }
            Field { Layout.maximumWidth: 90; value: Config.value("appearance.night_start", "20:00"); pattern: page.time; onAccepted: text => Config.set("appearance.night_start", text) }
            Item { Layout.fillWidth: true }
        }
        Setting {
            id: colours
            readonly property bool fixed: !!Config.look(Config.values, "palette." + Sora.scheme)
            name: "Colours"
            detail: fixed ? "Fixed by the preset" : "Follow the wallpaper"
            Box { visible: colours.fixed; implicitHeight: 26; text: "FOLLOW THE WALLPAPER"; onClicked: Config.unset("palette.light", "palette.dark") }
        }
    }
    Card {
        title: "WALLPAPER"
        Setting {
            name: page.file(Config.wallpaper) || "None"
            detail: "In use now"
            Box { implicitHeight: 26; text: "CHOOSE…"; onClicked: Quickshell.execDetached(["sora-wallpaper", "pick"]) }
            Box { implicitHeight: 26; text: "RANDOM"; onClicked: Quickshell.execDetached(["sora-wallpaper", "random"]) }
        }
        Repeater {
            model: ["light", "dark"]
            Setting {
                id: side
                required property string modelData
                readonly property string path: Config.value("wallpaper." + modelData, "")
                name: "Only for " + modelData
                detail: page.file(path) || "The same one"
                keys: ["wallpaper." + modelData]
                Box { implicitHeight: 26; text: "TAKE THE ONE IN USE"; onClicked: if (Config.wallpaper) Config.set("wallpaper." + side.modelData, Config.wallpaper) }
            }
        }
    }
    Card {
        title: "WINDOWS"
        Setting { name: "Corner radius"; keys: ["appearance.border_radius"]; Slide { key: "appearance.border_radius"; to: 32; fallback: 10; unit: " px" } }
        Setting { name: "Border"; keys: ["appearance.border_width"]; Slide { key: "appearance.border_width"; to: 8; fallback: 2; unit: " px" } }
        Setting { name: "Gaps between windows"; keys: ["appearance.gaps_in"]; Slide { key: "appearance.gaps_in"; to: 48; fallback: 8; unit: " px" } }
        Setting { name: "Gaps at the edges"; keys: ["appearance.gaps_out"]; Slide { key: "appearance.gaps_out"; to: 64; fallback: 12; unit: " px" } }
        Setting { name: "Window opacity"; keys: ["appearance.opacity"]; Slide { key: "appearance.opacity"; from: 0.3; to: 1; step: 0.01; fallback: 1 } }
        Setting { name: "Panel opacity"; keys: ["shell.opacity"]; Slide { key: "shell.opacity"; from: 0.3; to: 1; step: 0.01; fallback: 0.94 } }
        Setting { name: "Blur"; keys: ["appearance.blur_enabled"]; Toggle { key: "appearance.blur_enabled" } }
        Setting { name: "Blur strength"; keys: ["appearance.blur_radius"]; Slide { key: "appearance.blur_radius"; from: 1; to: 64; fallback: 18; unit: " px" } }
        Setting { name: "Blur passes"; detail: "More is softer and costs more"; keys: ["appearance.blur_passes"]; Slide { key: "appearance.blur_passes"; from: 1; to: 8; fallback: 3 } }
    }
    Card {
        title: "TILING AND ANIMATIONS"
        component Style: Setting {
            id: style
            property string event: ""
            property string part: "style"
            property string usual: ""
            property var names: []
            keys: ["animations." + event + "." + part]
            Choice {
                options: style.names.map(name => ({ text: { slidevert: "SLIDE↕", slidefade: "FADE→" }[name] ?? name.toUpperCase(), value: name }))
                value: Config.value(style.keys[0], style.usual)
                onChosen: value => Config.set(style.keys[0], value)
            }
        }
        Setting {
            name: "Tiling"
            detail: "For all workspaces"
            keys: ["general.layout"]
            Choice { options: ["spiral", "master", "grid"].map(name => ({ text: name.toUpperCase(), value: name })); value: Config.value("general.layout", "spiral"); onChosen: value => Config.set("general.layout", value) }
        }
        Setting { name: "Animations"; keys: ["animations.enabled"]; Toggle { key: "animations.enabled" } }
        Setting { name: "Their speed"; keys: ["animations.speed"]; Slide { key: "animations.speed"; from: 0.2; to: 3; step: 0.1; fallback: 1; unit: "×" } }
        Style { name: "Windows appear"; event: "window_open"; usual: "zoom"; names: ["fade", "zoom", "popin", "slide", "drop", "squash"] }
        Style { name: "Windows disappear"; event: "window_close"; usual: "zoom"; names: ["fade", "zoom", "popin", "slide", "drop", "squash"] }
        Style { name: "Workspaces change"; event: "workspace"; usual: "slide"; names: ["slide", "slidevert", "fade", "slidefade", "zoom", "stack"] }
        Style { name: "Windows move"; event: "window_move"; part: "curve"; usual: "smooth"; names: ["smooth", "gentle", "bouncy", "snappy"] }
    }
}
