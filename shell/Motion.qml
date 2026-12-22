// How long things take, in milliseconds. One rhythm for the whole shell.
pragma Singleton
import Quickshell
import QtQuick

Singleton {
    /// Panels and cards coming in and going out.
    readonly property int enter: 450
    readonly property int leave: 300
    /// Highlights, levels, small things inside a panel.
    readonly property int quick: 180
}
