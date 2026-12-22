// Colours of the current wallpaper, written by sora-wallpaper. Changes show up
// at once; without the file the Gruvbox/amber defaults below are used.
import Quickshell
import Quickshell.Io
import QtQuick

Scope {
    id: theme

    property color background: "#1d2021"
    property color surface: "#3c3836"
    property color outline: "#504945"
    property color muted: "#a89984"
    property color foreground: "#ebdbb2"
    property color accent: "#fabd2f"
    property color accentDim: "#d79921"
    property color alert: "#fb4934"

    component Fade: ColorAnimation { duration: 250 }
    Behavior on background { Fade {} }
    Behavior on surface { Fade {} }
    Behavior on outline { Fade {} }
    Behavior on muted { Fade {} }
    Behavior on foreground { Fade {} }
    Behavior on accent { Fade {} }
    Behavior on accentDim { Fade {} }
    Behavior on alert { Fade {} }

    FileView {
        id: file
        path: (Quickshell.env("XDG_CONFIG_HOME") || Quickshell.env("HOME") + "/.config")
            + "/sora/theme/colors.json"
        watchChanges: true
        printErrors: false
        onFileChanged: reload()
        // A file that does not exist yet is not watched.
        onLoadFailed: retry.start()
        onLoaded: {
            try {
                const colors = JSON.parse(text());
                for (const name in colors)
                    if (name in theme) theme[name] = colors[name];
            } catch (error) {
                console.warn("theme:", error);
            }
        }
    }
    Timer { id: retry; interval: 2000; onTriggered: file.reload() }
}
