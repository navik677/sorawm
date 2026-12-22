// Wallpaper picker: a grid of thumbnails over the desktop. Everything real is
// done by `sora-wallpaper`, which also starts this with `sora-wallpaper pick`.
//
// Type to search, arrows or mouse to choose, Enter or click to use a picture,
// Ctrl+R for a random one, Esc to close.
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import QtQuick

ShellRoot {
    id: root

    readonly property string helper: Quickshell.env("SORA_WALLPAPER") || "sora-wallpaper"
    readonly property string font: "JetBrainsMono Nerd Font, JetBrains Mono, monospace"
    property var pictures: []
    property bool loading: true
    property string error: ""
    readonly property var matches: {
        const words = search.text.toLowerCase().split(/\s+/).filter(word => word);
        return pictures.filter(p => words.every(word => p.name.toLowerCase().includes(word)));
    }

    function use(args) {
        if (apply.running) return;
        error = "";
        apply.command = [helper].concat(args);
        apply.running = true;
        panel.visible = false;
    }
    function useSelected() {
        const picture = matches[grid.currentIndex];
        if (picture) use(["set", picture.path]);
    }

    Theme { id: theme }

    Process {
        id: list
        command: [root.helper, "list"]
        running: true
        property var found: []
        stdout: SplitParser {
            onRead: line => {
                const [current, path, thumbnail] = line.split("\t");
                list.found.push({
                    current: current === "1",
                    path: path,
                    name: path.slice(path.lastIndexOf("/") + 1),
                    thumbnail: thumbnail
                });
                publish.start();
            }
        }
        onExited: { publish.stop(); list.publishNow(); root.loading = false; }

        // One new model per frame, not per picture.
        function publishNow() {
            const first = root.pictures.length === 0;
            const index = grid.currentIndex;
            root.pictures = found.slice();
            if (search.text) return;
            const current = found.findIndex(p => p.current);
            const target = !grid.touched && current >= 0 ? current : first ? 0 : index;
            // The grid takes over a new model only after this function.
            Qt.callLater(() => grid.select(target));
        }
    }
    Timer { id: publish; interval: 60; onTriggered: list.publishNow() }

    Process {
        id: apply
        stderr: StdioCollector { id: complaint }
        onExited: code => {
            if (code === 0) { Qt.quit(); return; }
            root.error = complaint.text.trim() || "sora-wallpaper failed";
            panel.visible = true;
        }
    }

    PanelWindow {
        id: panel
        anchors { top: true; bottom: true; left: true; right: true }
        exclusionMode: ExclusionMode.Ignore
        color: "transparent"
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.namespace: "sora-wallpaper"
        WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive

        MouseArea { anchors.fill: parent; onClicked: Qt.quit() }

        Rectangle {
            id: box
            anchors.centerIn: parent
            width: Math.min(1060, panel.width - 48)
            height: Math.min(720, panel.height - 48)
            radius: 10
            color: Qt.alpha(theme.background, 0.94)
            border { width: 1; color: theme.outline }

            MouseArea { anchors.fill: parent }

            Item {
                id: header
                anchors { top: parent.top; left: parent.left; right: parent.right; margins: 18 }
                height: 36

                TextInput {
                    id: search
                    anchors { left: parent.left; right: counter.left; rightMargin: 16; verticalCenter: parent.verticalCenter }
                    focus: true
                    clip: true
                    color: theme.foreground
                    selectionColor: theme.outline
                    font { family: root.font; pixelSize: 17 }
                    onTextEdited: { grid.touched = true; grid.select(0); }
                    Keys.onPressed: event => {
                        const last = grid.count - 1;
                        const move = step => grid.move(Math.max(0, Math.min(last, grid.currentIndex + step)));
                        const page = grid.columns * Math.max(1, Math.floor(grid.height / grid.cellHeight));
                        event.accepted = true;
                        if (event.key === Qt.Key_Escape) Qt.quit();
                        else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) root.useSelected();
                        else if (event.key === Qt.Key_R && event.modifiers & Qt.ControlModifier) root.use(["random"]);
                        else if (event.key === Qt.Key_Left) move(-1);
                        else if (event.key === Qt.Key_Right) move(1);
                        else if (event.key === Qt.Key_Up) { if (grid.currentIndex >= grid.columns) move(-grid.columns); }
                        else if (event.key === Qt.Key_Down) move(grid.columns);
                        else if (event.key === Qt.Key_PageUp) move(-page);
                        else if (event.key === Qt.Key_PageDown) move(page);
                        else event.accepted = false;
                    }
                    Text {
                        visible: !search.text
                        text: "Search wallpapers"
                        color: theme.muted
                        font: search.font
                    }
                }
                Text {
                    id: counter
                    anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                    text: (grid.count ? grid.currentIndex + 1 : 0) + " / " + grid.count
                    color: theme.muted
                    font { family: root.font; pixelSize: 14 }
                }
                Rectangle {
                    anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
                    height: 1
                    color: theme.outline
                }
            }

            GridView {
                id: grid
                anchors { top: header.bottom; bottom: footer.top; left: parent.left; right: parent.right; margins: 12 }
                readonly property int columns: Math.max(1, Math.floor(width / 250))
                /// The user has moved: do not jump to the current wallpaper.
                property bool touched: false
                cellWidth: Math.floor(width / columns)
                cellHeight: Math.round((cellWidth - 12) * 9 / 16) + 12
                clip: true
                model: root.matches
                boundsBehavior: Flickable.StopAtBounds

                function select(index) {
                    currentIndex = Math.max(0, Math.min(grid.count - 1, index));
                    positionViewAtIndex(currentIndex, GridView.Contain);
                }
                function move(index) { touched = true; select(index); }

                delegate: Item {
                    id: cell
                    required property var modelData
                    required property int index
                    readonly property bool selected: GridView.isCurrentItem
                    width: grid.cellWidth
                    height: grid.cellHeight

                    Rectangle {
                        anchors { fill: parent; margins: 3 }
                        radius: 6
                        color: theme.surface
                        border { width: 3; color: cell.selected ? theme.accent : "transparent" }

                        Image {
                            anchors { fill: parent; margins: 3 }
                            source: "file://" + encodeURI(cell.modelData.thumbnail)
                            asynchronous: true
                            fillMode: Image.PreserveAspectCrop
                        }
                        Rectangle {
                            visible: cell.modelData.current
                            anchors { right: parent.right; top: parent.top; margins: 8 }
                            width: label.implicitWidth + 14
                            height: 22
                            radius: 11
                            color: theme.accent
                            Text {
                                id: label
                                anchors.centerIn: parent
                                text: "current"
                                color: theme.background
                                font { family: root.font; pixelSize: 12; bold: true }
                            }
                        }
                    }
                    MouseArea {
                        anchors.fill: parent
                        hoverEnabled: true
                        // Not on enter: scrolling moves pictures under the pointer.
                        onPositionChanged: { grid.touched = true; grid.currentIndex = cell.index; }
                        onClicked: { grid.currentIndex = cell.index; root.useSelected(); }
                    }
                }

                Text {
                    anchors.centerIn: parent
                    visible: grid.count === 0
                    text: root.loading ? "Loading…" : root.pictures.length ? "Nothing found" : "No pictures in the wallpaper folder"
                    color: theme.muted
                    font { family: root.font; pixelSize: 16 }
                }
            }

            Text {
                id: footer
                anchors { bottom: parent.bottom; left: parent.left; right: parent.right; margins: 16 }
                horizontalAlignment: Text.AlignHCenter
                elide: Text.ElideMiddle
                textFormat: Text.PlainText
                text: root.error || (root.matches[grid.currentIndex]?.name ?? "")
                color: root.error ? theme.alert : theme.foreground
                font { family: root.font; pixelSize: 14 }
            }
        }
    }
}
