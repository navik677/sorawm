// Minimal external sora shell: a clean bar driven by sora's IPC event
// stream (`sora-cli subscribe`), with clickable workspaces, a taskbar
// backed by zwlr-foreign-toplevel-management, active window title, battery
// status and clock.
//
// Lives outside the compositor on purpose: the shell is a separate module.
// The only coupling to sora is the control socket reached through `sora-cli`.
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
        color: "#cc1e1e2e"

        // Override with SORA_CLI=... if sora-cli lives elsewhere.
        readonly property string soraCli: {
            const env = Quickshell.env("SORA_CLI");
            return env && env.length > 0 ? env : "sora-cli";
        }
        property int workspaceCount: 0
        property int activeWorkspace: 0
        property string activeTitle: ""
        property string batteryPercent: ""
        readonly property color fg: "#cdd6f4"
        readonly property color accent: "#89b4fa"
        readonly property color surface: "#313244"
        readonly property color surfaceHover: "#585b70"

        function handleLine(rawLine) {
            const line = String(rawLine).trim();
            if (line.startsWith("workspace ")) {
                const m = line.match(/active=(\d+)\s+count=(\d+)/);
                if (m) {
                    bar.activeWorkspace = Number(m[1]);
                    bar.workspaceCount = Number(m[2]);
                }
                return;
            }
            if (line.startsWith("activewindow ")) {
                const rest = line.slice("activewindow ".length);
                if (rest === "none" || rest.length === 0) {
                    bar.activeTitle = "";
                } else {
                    // Drop the trailing " WxH" geometry.
                    bar.activeTitle = rest.replace(/\s+\d+x\d+$/, "");
                }
            }
        }

        // Event stream: workspace/active-window updates without polling.
        Process {
            id: subscribe
            command: [bar.soraCli, "subscribe"]
            running: true
            stdout: SplitParser {
                splitMarker: "\n"
                onRead: data => bar.handleLine(data)
            }
            onExited: subscribeRestart.restart()
        }
        Timer {
            id: subscribeRestart
            interval: 1000
            onTriggered: subscribe.running = true
        }

        // Minimal battery status (hidden on machines without a battery).
        Process {
            id: batteryProc
            command: [
                "sh",
                "-c",
                "cat /sys/class/power_supply/BAT*/capacity 2>/dev/null | head -n1"
            ]
            stdout: StdioCollector {
                onStreamFinished: bar.batteryPercent = String(text).trim()
            }
        }
        Timer {
            interval: 30000
            running: true
            repeat: true
            triggeredOnStart: true
            onTriggered: {
                batteryProc.running = false;
                batteryProc.running = true;
            }
        }

        // Left: workspace pills.
        Row {
            anchors.left: parent.left
            anchors.leftMargin: 8
            anchors.verticalCenter: parent.verticalCenter
            spacing: 6

            Text {
                text: "sora"
                color: bar.fg
                font.pixelSize: 13
                font.bold: true
                anchors.verticalCenter: parent.verticalCenter
            }

            Repeater {
                model: bar.workspaceCount
                delegate: Rectangle {
                    width: 26
                    height: 24
                    radius: 6
                    anchors.verticalCenter: parent.verticalCenter
                    color:
                        bar.activeWorkspace === modelData
                        ? bar.accent
                        : mouseArea.pressed
                          ? bar.surfaceHover
                          : bar.surface
                    Text {
                        anchors.centerIn: parent
                        text: modelData + 1
                        color: bar.activeWorkspace === modelData ? "#1e1e2e" : bar.fg
                        font.pixelSize: 12
                    }
                    MouseArea {
                        id: mouseArea
                        anchors.fill: parent
                        onClicked:
                            Quickshell.execDetached([
                                bar.soraCli,
                                "workspace",
                                String(modelData),
                            ])
                    }
                }
            }
        }

        // Center: active window title.
        Text {
            anchors.centerIn: parent
            width: Math.min(parent.width * 0.35, 420)
            text: bar.activeTitle
            color: bar.fg
            font.pixelSize: 13
            elide: Text.ElideRight
            horizontalAlignment: Text.AlignHCenter
        }

        // Right: taskbar + battery + clock.
        Row {
            anchors.right: parent.right
            anchors.rightMargin: 8
            anchors.verticalCenter: parent.verticalCenter
            spacing: 8

            Repeater {
                model: ToplevelManager.toplevels
                delegate: Rectangle {
                    width: Math.min(taskTitle.implicitWidth + 16, 140)
                    height: 24
                    radius: 6
                    anchors.verticalCenter: parent.verticalCenter
                    color: modelData.activated ? bar.accent : bar.surface
                    MouseArea {
                        anchors.fill: parent
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        onClicked: mouse => {
                            if (mouse.button === Qt.RightButton) {
                                modelData.close();
                            } else {
                                modelData.activate();
                            }
                        }
                    }
                    Text {
                        id: taskTitle
                        anchors.fill: parent
                        anchors.leftMargin: 8
                        anchors.rightMargin: 8
                        verticalAlignment: Text.AlignVCenter
                        elide: Text.ElideRight
                        text:
                            modelData.title.length > 0
                            ? modelData.title
                            : modelData.appId
                        color: modelData.activated ? "#1e1e2e" : bar.fg
                        font.pixelSize: 12
                    }
                }
            }

            Text {
                visible: bar.batteryPercent.length > 0
                text: bar.batteryPercent + "%"
                color: bar.fg
                font.pixelSize: 12
                anchors.verticalCenter: parent.verticalCenter
            }

            Text {
                id: clock
                color: bar.fg
                font.pixelSize: 13
                anchors.verticalCenter: parent.verticalCenter
                Timer {
                    interval: 1000
                    running: true
                    repeat: true
                    triggeredOnStart: true
                    onTriggered:
                        clock.text = new Date().toLocaleTimeString(
                            Qt.locale(),
                            "HH:mm"
                        )
                }
            }
        }
    }
}
