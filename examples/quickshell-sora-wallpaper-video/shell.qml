// A video as wallpaper, without sound and without end. `sora-wallpaper` starts and
// stops this; a still picture of the video lies below it until it plays.
import Quickshell
import Quickshell.Wayland
import QtMultimedia
import QtQuick

ShellRoot {
    id: root
    readonly property string file: Quickshell.env("SORA_WALLPAPER_VIDEO") ?? ""

    Variants {
        model: Quickshell.screens
        PanelWindow {
            required property ShellScreen modelData
            screen: modelData
            anchors { top: true; bottom: true; left: true; right: true }
            exclusionMode: ExclusionMode.Ignore
            color: "transparent"
            mask: Region {}
            WlrLayershell.layer: WlrLayer.Background
            WlrLayershell.namespace: "sora-wallpaper-video"

            VideoOutput { id: picture; anchors.fill: parent; fillMode: VideoOutput.PreserveAspectCrop }
            MediaPlayer {
                id: player
                source: "file://" + encodeURIComponent(root.file).replace(/%2F/g, "/")
                videoOutput: picture
                loops: MediaPlayer.Infinite
                // Nobody sees it behind a fullscreen window.
                readonly property bool hidden: ToplevelManager.activeToplevel?.fullscreen ?? false
                onHiddenChanged: hidden ? pause() : play()
                Component.onCompleted: play()
                // The still picture stays.
                onErrorOccurred: (error, text) => { console.error("video wallpaper:", text); Qt.exit(1); }
            }
        }
    }
}
