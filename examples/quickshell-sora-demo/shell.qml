// Minimal external sora shell: a bar that discovers its workspaces from the
// compositor over IPC and switches them on click.
//
// Lives outside the compositor repo on purpose: the shell is a separate
// module (like waybar or any other Quickshell config). The only coupling to
// sora is the control socket, reached through `sora-cli`.
import Quickshell
import Quickshell.Io
import Quickshell.Wayland._ToplevelManagement
import QtQuick

ShellRoot {
    PanelWindow {
        id: bar
        anchors {
            top: true
            left: true
            right: true
        }
        exclusiveZone: 36
        implicitHeight: 36
        color: "#1e1e2e"

        // Override with SORA_CLI=... if sora-cli lives elsewhere.
        readonly property string soraCli: {
            const env = Quickshell.env("SORA_CLI");
            return env && env.length > 0 ? env : "sora-cli";
        }
        property int workspaceCount: 0
        property int activeWorkspace: -1

        // Poll the compositor: "active=N count=M".
        Process {
            id: query
            command: [bar.soraCli, "workspaces"]
            stdout: StdioCollector {
                onStreamFinished: {
                    const m = String(text).match(/active=(\d+)\s+count=(\d+)/);
                    if (m) {
                        bar.activeWorkspace = Number(m[1]);
                        bar.workspaceCount = Number(m[2]);
                    }
                }
            }
        }

        Timer {
            interval: 1000
            running: true
            repeat: true
            onTriggered: {
                query.running = false;
                query.running = true;
            }
        }

        Row {
            anchors.centerIn: parent
            spacing: 8

            Text {
                text: "sora"
                color: "#cdd6f4"
                font.pixelSize: 14
                anchors.verticalCenter: parent.verticalCenter
            }

            Repeater {
                model: bar.workspaceCount
                delegate: Rectangle {
                    width: 28
                    height: 28
                    radius: 6
                    color:
                        bar.activeWorkspace === modelData
                        ? "#89b4fa"
                        : mouseArea.pressed
                          ? "#585b70"
                          : "#313244"
                    MouseArea {
                        id: mouseArea
                        anchors.fill: parent
                        onClicked:
                            Quickshell.execDetached([
                                bar.soraCli,
                                "workspace",
                                String(modelData + 1),
                            ])
                    }
                    Text {
                        anchors.centerIn: parent
                        text: modelData + 1
                        color: "#cdd6f4"
                        font.pixelSize: 13
                    }
                }
            }

            // Taskbar: real windows via foreign-toplevel management
            // (Quickshell speaks the zwlr variant; sora serves both).
            Repeater {
                model: ToplevelManager.toplevels
                delegate: Rectangle {
                    width: taskTitle.implicitWidth + 16
                    height: 28
                    radius: 6
                    color: modelData.activated ? "#89b4fa" : "#313244"
                    MouseArea {
                        anchors.fill: parent
                        onClicked: modelData.activate()
                    }
                    Text {
                        id: taskTitle
                        anchors.centerIn: parent
                        text:
                            modelData.title.length > 0
                            ? modelData.title
                            : modelData.appId
                        color: "#cdd6f4"
                        font.pixelSize: 13
                    }
                }
            }

            Text {
                id: clock
                color: "#cdd6f4"
                font.pixelSize: 14
                anchors.verticalCenter: parent.verticalCenter
                Timer {
                    interval: 1000
                    running: true
                    repeat: true
                    triggeredOnStart: true
                    onTriggered:
                        clock.text = new Date().toLocaleTimeString(
                            Qt.locale(),
                            "HH:mm:ss"
                        )
                }
            }
        }
    }
}