// Wallpaper picker: a panel above the bar with a carousel of thumbnails. The
// desktop behind it previews the picture in the middle and its colours. It is framed like the
// windows of sora: same corners, border width and colours.
// Everything real is done by `sora-wallpaper`, which also starts this with
// `sora-wallpaper pick`.
//
// Type to search, arrows, wheel or mouse to choose, Enter or click to use a
// picture, Ctrl+R for a random one, Esc to close.
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Widgets
import QtQuick
import QtQuick.Effects

ShellRoot {
    id: root

    readonly property string helper: Quickshell.env("SORA_WALLPAPER") || "sora-wallpaper"
    /// Qt takes one family, not a list with commas.
    readonly property string font: {
        const installed = Qt.fontFamilies();
        return ["JetBrainsMono Nerd Font", "JetBrains Mono"].find(name => installed.includes(name)) ?? "monospace";
    }
    readonly property int radius: Number(Quickshell.env("SORA_BORDER_RADIUS") || 0)
    readonly property int border: Math.max(1, Number(Quickshell.env("SORA_BORDER_WIDTH") || 0))
    /// Path -> { name, thumbnail }, and the paths in display order.
    property var info: ({})
    property var pictures: []
    property string current: ""
    property bool loading: true
    property string error: ""
    readonly property var matches: {
        const words = search.text.toLowerCase().split(/\s+/).filter(word => word);
        return pictures.filter(path => words.every(word => info[path].name.toLowerCase().includes(word)));
    }
    readonly property string selected: matches[carousel.currentIndex] ?? ""

    /// Whether the drawer is out; it slides in and out when this changes.
    property bool open: false
    /// Quit once the drawer is gone. Not while a picture is being applied: the
    /// preview has to stay until the real wallpaper is drawn.
    property bool leaving: false

    function close() {
        if (apply.busy) return;
        leaving = true;
        open = false;
        preview.show("");
        // Ends the helper, which puts the old colours back.
        colours.stdinEnabled = false;
    }
    function use(args) {
        if (apply.busy || leaving) return;
        error = "";
        apply.command = [helper].concat(args);
        apply.busy = true;
        apply.startWhenIdle();
        open = false;
    }
    function useSelected() {
        if (selected) use(["set", selected]);
    }

    Component.onCompleted: open = true

    Theme { id: theme }

    Process {
        id: list
        command: [root.helper, "list"]
        running: true
        property var paths: []
        stdout: SplitParser {
            onRead: line => {
                const [current, path, thumbnail] = line.split("\t");
                root.info[path] = { name: path.slice(path.lastIndexOf("/") + 1), thumbnail: thumbnail };
                if (current === "1") root.current = path;
                list.paths.push(path);
                publish.start();
            }
        }
        onExited: { publish.stop(); list.publishNow(); root.loading = false; }

        // One change of the model per frame, not per picture.
        function publishNow() {
            root.pictures = paths.slice();
            if (!carousel.touched) Qt.callLater(carousel.toCurrent);
        }
    }
    Timer { id: publish; interval: 60; onTriggered: list.publishNow() }

    // Shows the colours of a picture on the whole desktop, for as long as it runs.
    Process {
        id: colours
        command: [root.helper, "preview"]
        running: true
        stdinEnabled: true
        /// Lines not answered yet.
        property int pending: 0

        function show(path) {
            if (!running) return;
            pending++;
            write(path + "\n");
        }
        stdout: SplitParser { onRead: { colours.pending--; apply.startWhenIdle(); } }
        onExited: { pending = 0; apply.startWhenIdle(); }
    }

    Process {
        id: apply
        /// Running, or waiting for the last preview: that would overwrite the
        /// new colours.
        property bool busy: false
        function startWhenIdle() {
            if (busy && colours.pending === 0) running = true;
        }
        stderr: StdioCollector { id: complaint }
        onExited: code => {
            if (code === 0) { Qt.quit(); return; }
            busy = false;
            root.error = complaint.text.trim() || "sora-wallpaper failed";
            root.open = true;
        }
    }

    // The preview: above the wallpaper, below everything else.
    PanelWindow {
        id: preview
        anchors { top: true; bottom: true; left: true; right: true }
        exclusionMode: ExclusionMode.Ignore
        color: "transparent"
        // Nothing here takes clicks.
        mask: Region {}
        WlrLayershell.layer: WlrLayer.Background
        WlrLayershell.namespace: "sora-wallpaper-preview"

        /// Shown or loading; empty for the real wallpaper.
        property string path: ""
        property Item front: first
        readonly property Item back: front === first ? second : first

        function show(wanted) {
            if (wanted === root.current) wanted = "";
            if (wanted === path) return;
            path = wanted;
            colours.show(wanted);
            back.path = "";
            if (wanted) back.path = wanted;
            else front.opacity = 0;
        }
        function ready(picture) {
            if (picture !== back || picture.path !== path) return;
            const old = front;
            front = picture;
            picture.z = 1;
            old.z = 0;
            picture.opacity = 1;
        }

        component Picture: Image {
            id: picture
            property string path: ""
            property bool broken: false
            anchors.fill: parent
            asynchronous: true
            cache: false
            opacity: 0
            fillMode: Image.PreserveAspectCrop
            sourceSize: Qt.size(width * Screen.devicePixelRatio, height * Screen.devicePixelRatio)
            // Qt may lack a loader for the format; thumbnails are always JPEG.
            source: path ? "file://" + encodeURIComponent(broken ? root.info[path].thumbnail : path).replace(/%2F/g, "/") : ""
            onPathChanged: { broken = false; if (path) { fade.enabled = false; opacity = 0; fade.enabled = true; } }
            onStatusChanged: {
                if (status === Image.Ready) preview.ready(picture);
                else if (status === Image.Error && !broken) broken = true;
            }
            Behavior on opacity { id: fade; NumberAnimation { duration: 350; easing.type: Easing.InOutQuad } }
        }
        Picture { id: first }
        Picture { id: second }
    }
    // Large pictures take a while to load; not every one passed is worth it.
    Timer {
        id: previewSoon
        interval: 150
        onTriggered: if (root.open && carousel.touched) preview.show(root.selected)
    }
    onSelectedChanged: previewSoon.restart()

    PanelWindow {
        id: panel
        anchors { top: true; bottom: true; left: true; right: true }
        // Stands on a bar at the bottom instead of covering it.
        exclusionMode: ExclusionMode.Normal
        exclusiveZone: 0
        color: "transparent"
        visible: root.open || drawer.shown > 0
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.namespace: "sora-wallpaper"
        WlrLayershell.keyboardFocus: root.open ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None

        MouseArea { anchors.fill: parent; onClicked: root.close() }

        Item {
            id: drawer
            readonly property int padding: 16
            /// Distance to the bar or the edge of the screen.
            readonly property int gap: 8
            /// 0 hidden below the edge, 1 completely out.
            property real shown: root.open ? 1 : 0

            anchors.horizontalCenter: parent.horizontalCenter
            y: panel.height - (height + gap) * shown
            width: Math.max(520, carousel.width) + padding * 2
            height: carousel.height + searchBar.height + padding * 3

            Behavior on shown {
                NumberAnimation {
                    duration: root.open ? 450 : 250
                    easing.type: Easing.BezierSpline
                    easing.bezierCurve: root.open ? [0.05, 0.7, 0.1, 1, 1, 1] : [0.3, 0, 0.8, 0.15, 1, 1]
                }
            }
            Behavior on width {
                NumberAnimation { duration: 400; easing.type: Easing.BezierSpline; easing.bezierCurve: [0.05, 0.7, 0.1, 1, 1, 1] }
            }
            onShownChanged: if (shown === 0 && root.leaving) quit.start()

            Rectangle {
                anchors.fill: parent
                radius: root.radius
                color: Qt.alpha(theme.background, 0.94)
                border { width: root.border; color: theme.accent }
            }
            MouseArea { anchors.fill: parent }

            PathView {
                id: carousel
                readonly property int pictureWidth: 280
                readonly property int itemWidth: pictureWidth * 0.8 + 24
                /// Odd, so that one picture is in the middle.
                readonly property int visibleItems: {
                    const room = Math.floor((panel.width - drawer.padding * 2 - drawer.gap * 2) / itemWidth);
                    const items = Math.max(1, Math.min(9, room, root.matches.length));
                    return items % 2 ? items : items - 1;
                }
                /// The user has moved: do not jump to the current wallpaper.
                property bool touched: false

                function toCurrent() {
                    currentIndex = Math.max(0, root.matches.indexOf(root.current));
                }
                function step(by) {
                    if (count === 0) return;
                    touched = true;
                    root.error = "";
                    if (by === 1) incrementCurrentIndex();
                    else if (by === -1) decrementCurrentIndex();
                    else currentIndex = ((currentIndex + by) % count + count) % count;
                }

                anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: drawer.padding }
                width: visibleItems * itemWidth
                height: 200
                model: ScriptModel { values: root.matches }
                pathItemCount: visibleItems
                cacheItemCount: 4
                snapMode: PathView.SnapToItem
                highlightRangeMode: PathView.StrictlyEnforceRange
                preferredHighlightBegin: 0.5
                preferredHighlightEnd: 0.5
                onMovementStarted: touched = true

                path: Path {
                    startX: 0
                    startY: carousel.height / 2
                    PathAttribute { name: "z"; value: 0 }
                    PathLine { x: carousel.width / 2; relativeY: 0 }
                    PathAttribute { name: "z"; value: 1 }
                    PathLine { x: carousel.width; relativeY: 0 }
                }

                delegate: Item {
                    id: item
                    required property string modelData
                    required property int index
                    readonly property bool selected: PathView.isCurrentItem
                    readonly property var picture: root.info[modelData]

                    width: carousel.pictureWidth
                    height: frame.height + label.height + 8
                    z: PathView.z ?? 0
                    scale: selected ? 1 : 0.8
                    opacity: PathView.onPath ? 1 : 0
                    Behavior on scale {
                        NumberAnimation { duration: 400; easing.type: Easing.BezierSpline; easing.bezierCurve: [0.05, 0.7, 0.1, 1, 1, 1] }
                    }
                    Behavior on opacity { NumberAnimation { duration: 200 } }

                    RectangularShadow {
                        anchors.fill: frame
                        radius: frame.radius
                        blur: 24
                        offset.y: 4
                        color: "#90000000"
                        opacity: item.selected ? 1 : 0
                        Behavior on opacity { NumberAnimation { duration: 200 } }
                    }
                    ClippingRectangle {
                        id: frame
                        width: parent.width
                        height: Math.round(width * 9 / 16)
                        radius: root.radius
                        color: theme.surface
                        border { width: root.border; color: item.selected ? theme.accent : theme.outline }
                        Image {
                            anchors.fill: parent
                            source: "file://" + encodeURI(item.picture.thumbnail)
                            asynchronous: true
                            fillMode: Image.PreserveAspectCrop
                        }
                    }
                    Text {
                        id: label
                        anchors { top: frame.bottom; topMargin: 8; horizontalCenter: parent.horizontalCenter }
                        width: Math.min(implicitWidth, parent.width - 24)
                        elide: Text.ElideRight
                        textFormat: Text.PlainText
                        text: (/\.(mp4|webm|mkv|mov|gif)$/i.test(item.modelData) ? "▶ " : "") + item.picture.name
                        // The wallpaper in use.
                        color: item.modelData === root.current ? theme.accent : item.selected ? theme.foreground : theme.muted
                        font { family: root.font; pixelSize: 13; bold: true }
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.use(["set", item.modelData])
                    }
                }
            }
            WheelHandler {
                property real travel: 0
                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                onWheel: event => {
                    travel += event.angleDelta.y || event.angleDelta.x;
                    // Touchpads report a notch in many small parts.
                    while (Math.abs(travel) >= 120) {
                        carousel.step(travel > 0 ? -1 : 1);
                        travel -= Math.sign(travel) * 120;
                    }
                }
            }

            Text {
                anchors.centerIn: carousel
                visible: root.matches.length === 0
                text: root.loading ? "Loading…" : root.pictures.length ? "No wallpapers found" : "No pictures in the wallpaper folder"
                color: theme.muted
                font { family: root.font; pixelSize: 15; bold: true }
            }

            Rectangle {
                id: searchBar
                anchors { bottom: parent.bottom; left: parent.left; right: parent.right; margins: drawer.padding }
                height: 34
                radius: Math.min(root.radius, height / 2)
                color: "transparent"
                border { width: 1; color: theme.outline }

                Text {
                    id: prompt
                    anchors { left: parent.left; leftMargin: 12; verticalCenter: parent.verticalCenter }
                    text: ">"
                    color: theme.accent
                    font: search.font
                }
                TextInput {
                    id: search
                    anchors { left: prompt.right; leftMargin: 10; right: counter.left; rightMargin: 12; verticalCenter: parent.verticalCenter }
                    focus: true
                    clip: true
                    color: theme.foreground
                    selectionColor: theme.accentDim
                    font { family: root.font; pixelSize: 14; bold: true }
                    onTextEdited: {
                        root.error = "";
                        carousel.touched = true;
                        // The carousel takes over the matches after this.
                        Qt.callLater(() => { if (text) carousel.currentIndex = 0; else carousel.toCurrent(); });
                    }
                    Keys.onPressed: event => {
                        event.accepted = true;
                        if (event.key === Qt.Key_Escape) root.close();
                        else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) root.useSelected();
                        else if (event.key === Qt.Key_R && event.modifiers & Qt.ControlModifier) root.use(["random"]);
                        else if ([Qt.Key_Left, Qt.Key_Up, Qt.Key_Backtab].includes(event.key)) carousel.step(-1);
                        else if ([Qt.Key_Right, Qt.Key_Down, Qt.Key_Tab].includes(event.key)) carousel.step(1);
                        else if (event.key === Qt.Key_PageUp) carousel.step(-carousel.visibleItems);
                        else if (event.key === Qt.Key_PageDown) carousel.step(carousel.visibleItems);
                        else event.accepted = false;
                    }
                    Text {
                        visible: !search.text
                        width: parent.width
                        elide: Text.ElideRight
                        text: "Search wallpapers"
                        color: theme.muted
                        font: search.font
                    }
                }
                Text {
                    id: counter
                    anchors { right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
                    width: Math.min(implicitWidth, searchBar.width * 0.7)
                    elide: Text.ElideMiddle
                    textFormat: Text.PlainText
                    text: root.error || (root.matches.length ? (carousel.currentIndex + 1) + " / " + root.matches.length : "")
                    color: root.error ? theme.alert : theme.muted
                    font { family: root.font; pixelSize: 13; bold: true }
                }
            }
        }
    }
    // Lets the preview fade out and the old colours return first.
    Timer { id: quit; interval: 150; repeat: true; onTriggered: if (!colours.running) Qt.quit() }
}
