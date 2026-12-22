// Colours of the wallpaper (written by sora-wallpaper) and the settings from
// sora's config.toml and overrides.toml. Changes to all of them show up at once.
pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

Singleton {
    id: theme

    property color background: "#1d2021"
    property color surface: "#3c3836"
    property color outline: "#504945"
    property color muted: "#a89984"
    property color foreground: "#ebdbb2"
    property color accent: "#fabd2f"
    property color accentDim: "#d79921"
    property color alert: "#fb4934"
    /// "It runs": green whatever the wallpaper is.
    readonly property color good: light ? "#2c7a42" : "#7fc98a"
    readonly property bool light: Qt.color(background).hslLightness > 0.5

    component Fade: ColorAnimation { duration: 250 }
    Behavior on background { Fade {} }
    Behavior on surface { Fade {} }
    Behavior on outline { Fade {} }
    Behavior on muted { Fade {} }
    Behavior on foreground { Fade {} }
    Behavior on accent { Fade {} }
    Behavior on accentDim { Fade {} }
    Behavior on alert { Fade {} }

    readonly property color panel: Qt.alpha(background, Math.max(0.3, Math.min(1, number("shell", "opacity", 0.94))))
    /// Qt takes one family, not a list with commas.
    readonly property string font: {
        const installed = Qt.fontFamilies();
        return [settings["shell.font"], "JetBrainsMono Nerd Font", "JetBrains Mono"].find(name => installed.includes(name)) ?? "monospace";
    }

    readonly property int radius: Math.max(0, Math.min(16, number("appearance", "border_radius", 10)))
    readonly property int border: Math.max(1, Math.min(6, number("appearance", "border_width", 2)))
    readonly property bool edges: settings["shell.edges"] !== "false"
    /// Ask lrclib.net for lyrics.
    readonly property bool lyrics: settings["shell.lyrics"] === "true"
    readonly property string city: settings["shell.city"] ?? ""

    /// "section.key" -> text. Only plain `key = value` lines are needed here.
    readonly property var settings: Object.assign({}, base, overrides)
    property var base: ({})
    property var overrides: ({})
    function number(section, key, fallback) {
        const value = Number(settings[section + "." + key]);
        return Number.isFinite(value) ? value : fallback;
    }
    function parse(text) {
        const found = {};
        let section = "";
        for (const line of text.split("\n")) {
            const header = line.match(/^\s*\[\[?\s*([\w.-]+)\s*\]\]?/);
            if (header) { section = header[1]; continue; }
            const entry = line.match(/^\s*([\w-]+)\s*=\s*(?:"([^"]*)"|([^#\s]+))/);
            if (entry) found[section + "." + entry[1]] = entry[2] ?? entry[3];
        }
        return found;
    }

    readonly property string directory: (Quickshell.env("XDG_CONFIG_HOME") || Quickshell.env("HOME") + "/.config") + "/sora"

    FileView {
        path: theme.directory + "/config.toml"
        watchChanges: true
        printErrors: false
        onFileChanged: reload()
        onLoaded: theme.base = theme.parse(text())
    }
    FileView {
        id: upper
        path: theme.directory + "/overrides.toml"
        watchChanges: true
        printErrors: false
        onFileChanged: reload()
        onLoaded: theme.overrides = theme.parse(text())
        onLoadFailed: { theme.overrides = {}; again.start(); }
    }
    // A file that does not exist yet is not watched.
    Timer { id: again; interval: 2000; onTriggered: upper.reload() }
    FileView {
        id: colours
        path: theme.directory + "/theme/colors.json"
        watchChanges: true
        printErrors: false
        onFileChanged: reload()
        // A file that does not exist yet is not watched.
        onLoadFailed: retry.start()
        onLoaded: {
            try {
                const values = JSON.parse(text());
                for (const name in values)
                    if (name in theme) theme[name] = values[name];
            } catch (error) {
                console.warn("theme:", error);
            }
        }
    }
    Timer { id: retry; interval: 2000; onTriggered: colours.reload() }
}
