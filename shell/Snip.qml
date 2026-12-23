// The frozen screen to choose a part of: drag a region, click a window, or press
// Enter for everything. See `Shots` for what happens then.
import Quickshell
import Quickshell.Wayland
import QtQuick
import QtQuick.Layouts

PanelWindow {
    id: snip
    readonly property bool open: Shots.open
    readonly property bool picking: open && Shots.action === "colour"
    /// Drawing on the chosen part.
    property bool editing: false
    /// The part is on its way to a file.
    property bool taken: false
    /// Pixels of the picture for one of the shell.
    readonly property real ratio: width > 0 && frozen.implicitWidth > 0 ? frozen.implicitWidth / width : 1

    /// What is marked now, and whether by dragging.
    property rect marked: Qt.rect(0, 0, 0, 0)
    property bool dragging: false
    property int window: -1

    screen: Quickshell.screens.find(screen => screen.name === Shots.output?.name) ?? Quickshell.screens[0] ?? null
    anchors { top: true; bottom: true; left: true; right: true }
    exclusionMode: ExclusionMode.Ignore
    color: "transparent"
    visible: open || shown.value > 0
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "sora-shell-snip"
    WlrLayershell.keyboardFocus: open ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None

    onOpenChanged: {
        if (open) {
            editing = false;
            taken = false;
            loupe.wanted = loupe.ready = false;
            dragging = false;
            drawing.shapes = [];
            window = -1;
            marked = everything();
            if (Shots.whole === "window") {
                mark(Math.max(0, Shots.windows.findIndex(window => window.focused)));
                once.start();
            }
            keys.forceActiveFocus();
        }
    }
    // Without a question, as soon as the window of the shell is there to cut from.
    Timer { id: once; interval: 60; onTriggered: snip.choose() }
    Spring { id: shown; target: snip.open ? 1 : 0; settle: snip.open ? Motion.leave : Motion.quick }

    function everything() { return Qt.rect(0, 0, width, height); }
    /// Edges between the pixels of the picture, inside the screen.
    function exact(area) {
        const x = Math.max(0, Math.round(area.x * ratio)), y = Math.max(0, Math.round(area.y * ratio));
        const right = Math.min(Math.round(width * ratio), Math.round((area.x + area.width) * ratio)), bottom = Math.min(Math.round(height * ratio), Math.round((area.y + area.height) * ratio));
        return Qt.rect(x / ratio, y / ratio, Math.max(1, right - x) / ratio, Math.max(1, bottom - y) / ratio);
    }
    function mark(index) {
        window = index;
        const found = Shots.windows[index];
        marked = found ? exact(Qt.rect(found.x, found.y, found.width, found.height)) : everything();
    }
    function under(x, y) { return Shots.windows.findIndex(w => x >= w.x && y >= w.y && x < w.x + w.width && y < w.y + w.height); }

    function choose() {
        if (taken || !open) return;
        if (Shots.action === "colour") { copyColour(); return; }
        if (Shots.action === "record") {
            Shots.close();
            Recorder.start(marked.width >= width && marked.height >= height ? "" : [Math.round(marked.x + (Shots.output?.x ?? 0)) + "," + Math.round(marked.y + (Shots.output?.y ?? 0)), Math.round(marked.width) + "x" + Math.round(marked.height)].join(" "));
            return;
        }
        if (Shots.action === "edit" && !editing) { editing = true; return; }
        take(Shots.action);
    }
    function take(action) {
        taken = true;
        drawing.finishText();
        const file = Shots.runtime + "/sora-part-" + Date.now() + ".png";
        const size = Qt.size(Math.round(marked.width * ratio), Math.round(marked.height * ratio));
        const started = part.grabToImage(result => {
            if (result.saveToFile(file)) Shots.finish(file, action === "edit" ? "copy" : action);
            else Shots.tell("Screenshot not saved", file);
            Shots.close();
        }, size);
        if (!started) { Shots.tell("No screenshot", "The picture could not be cut"); Shots.close(); }
    }
    function copyColour() {
        Quickshell.execDetached(["wl-copy", "--", loupe.colour]);
        Shots.tell("Colour copied", loupe.colour);
        Shots.close();
    }

    // Cut from here, below everything: the same picture, with what was drawn on it.
    Item {
        id: part
        visible: snip.open
        x: 0; y: 0
        width: snip.marked.width
        height: snip.marked.height
        clip: true
        Image { x: -snip.marked.x; y: -snip.marked.y; width: snip.width; height: snip.height; source: frozen.source; cache: true; smooth: false }
        Drawings { width: parent.width; height: parent.height; shapes: drawing.shapes }
    }
    Image {
        id: frozen
        anchors.fill: parent
        source: Shots.picture ? "file://" + Shots.picture : ""
        smooth: false
        // Away at once: it is only a picture of what is behind it.
        visible: snip.open
    }

    // Glides between windows, follows the pointer exactly while dragging.
    Spring { id: gx; target: snip.marked.x; settle: Motion.quick; precision: 0.3; still: snip.dragging || snip.editing || shown.value < 0.05 }
    Spring { id: gy; target: snip.marked.y; settle: Motion.quick; precision: 0.3; still: gx.still }
    Spring { id: gw; target: snip.marked.width; settle: Motion.quick; precision: 0.3; still: gx.still }
    Spring { id: gh; target: snip.marked.height; settle: Motion.quick; precision: 0.3; still: gx.still }
    Item {
        anchors.fill: parent
        opacity: snip.picking ? 0 : Math.min(1, shown.value)
        component Shade: Rectangle { color: "#000000"; opacity: 0.5 }
        Shade { width: parent.width; height: gy.value }
        Shade { y: gy.value + gh.value; width: parent.width; height: Math.max(0, parent.height - y) }
        Shade { y: gy.value; width: gx.value; height: gh.value }
        Shade { x: gx.value + gw.value; y: gy.value; width: Math.max(0, parent.width - x); height: gh.value }
        Rectangle { x: gx.value - 2; y: gy.value - 2; width: gw.value + 4; height: gh.value + 4; color: "transparent"; border { width: 2; color: Theme.accent } }
        Box {
            visible: !snip.editing
            x: Math.max(8, Math.min(parent.width - width - 8, gx.value + gw.value / 2 - width / 2))
            // Below, above, or inside at the top: never under the tools at the bottom.
            y: gy.value + gh.value + 100 < parent.height ? gy.value + gh.value + 8 : gy.value > 36 ? gy.value - 30 : gy.value + 8
            button: false
            text: Math.round(snip.marked.width * snip.ratio) + " × " + Math.round(snip.marked.height * snip.ratio)
        }
    }

    Item {
        id: keys
        focus: true
        Keys.onPressed: event => {
            event.accepted = true;
            const count = Shots.windows.length;
            if (event.key === Qt.Key_Escape) Shots.close();
            else if (snip.editing) {
                if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) snip.take("edit");
                else if (event.key === Qt.Key_Z && event.modifiers & Qt.ControlModifier) drawing.undo();
                else if (event.key >= Qt.Key_1 && event.key < Qt.Key_1 + drawing.tools.length) drawing.tool = drawing.tools[event.key - Qt.Key_1];
                else event.accepted = false;
            }
            else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) { if (snip.window < 0) snip.marked = snip.everything(); snip.choose(); }
            else if ([Qt.Key_Tab, Qt.Key_Backtab].includes(event.key)) {
                const at = Shots.actions.findIndex(action => action.name === Shots.action), all = Shots.actions.length;
                Shots.action = Shots.actions[(at + (event.key === Qt.Key_Tab ? 1 : all - 1)) % all].name;
            }
            else if ([Qt.Key_Right, Qt.Key_Down].includes(event.key) && count) snip.mark((snip.window + 1) % count);
            else if ([Qt.Key_Left, Qt.Key_Up].includes(event.key) && count) snip.mark((Math.max(0, snip.window) + count - 1) % count);
            else event.accepted = false;
        }
    }
    MouseArea {
        id: area
        anchors.fill: parent
        enabled: snip.open && !snip.editing && !snip.taken
        visible: !snip.editing
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        cursorShape: Qt.CrossCursor
        property point from
        onPressed: mouse => { from = Qt.point(mouse.x, mouse.y); }
        onPositionChanged: mouse => {
            if (snip.picking) { loupe.look(mouse.x, mouse.y); return; }
            if (!(pressedButtons & Qt.LeftButton)) { snip.mark(snip.under(mouse.x, mouse.y)); return; }
            if (!snip.dragging && Math.hypot(mouse.x - from.x, mouse.y - from.y) < 5) return;
            snip.dragging = true;
            snip.window = -1;
            snip.marked = snip.exact(Qt.rect(Math.min(from.x, mouse.x), Math.min(from.y, mouse.y), Math.abs(mouse.x - from.x), Math.abs(mouse.y - from.y)));
        }
        onReleased: mouse => {
            if (mouse.button === Qt.RightButton) { Shots.close(); return; }
            if (snip.picking) loupe.look(mouse.x, mouse.y);
            else if (!snip.dragging) snip.mark(snip.under(mouse.x, mouse.y));
            snip.dragging = false;
            snip.choose();
        }
    }
    Loupe {
        id: loupe
        visible: snip.picking && ready
        picture: frozen
        ratio: snip.ratio
        room: Qt.size(snip.width, snip.height)
    }
    DrawingArea {
        id: drawing
        visible: snip.editing
        onWritten: keys.forceActiveFocus()
        x: snip.marked.x
        y: snip.marked.y
        width: snip.marked.width
        height: snip.marked.height
    }

    // ---- What to do with it
    Rectangle {
        id: bar
        anchors.horizontalCenter: parent.horizontalCenter
        // Out of the way of what is being drawn on.
        readonly property bool above: snip.picking ? loupe.ready && loupe.at.y > parent.height / 2
            : snip.editing && snip.marked.y + snip.marked.height > parent.height - 80 && snip.marked.y > 60
        y: (above ? 24 : parent.height - height - 24) + 60 * (1 - Math.min(1, shown.value)) * (above ? -1 : 1)
        width: row.implicitWidth + 24
        height: 44
        radius: Theme.radius
        color: Theme.panel
        border { width: Theme.border; color: Theme.accent }
        opacity: snip.dragging ? 0 : Math.min(1, shown.value)
        Behavior on opacity { NumberAnimation { duration: Motion.quick } }
        MouseArea { anchors.fill: parent; enabled: !snip.dragging }
        RowLayout {
            id: row
            anchors.centerIn: parent
            spacing: 6
            Repeater {
                model: snip.editing ? [] : Shots.actions
                Box {
                    required property var modelData
                    implicitHeight: 28
                    enabled: !snip.dragging
                    text: modelData.text
                    on: Shots.action === modelData.name
                    onClicked: Shots.action = modelData.name
                }
            }
            Label {
                visible: !snip.editing
                Layout.leftMargin: 8
                text: Shots.action === "colour" ? "Click copies the colour" : (Shots.actions.find(action => action.name === Shots.action)?.hint ?? "") + "   drag, click a window, or Enter for all"
                color: Theme.muted
                font { pixelSize: 12; bold: false }
            }
            Repeater {
                model: snip.editing ? drawing.tools : []
                Box { required property string modelData; implicitHeight: 28; text: modelData.toUpperCase(); on: drawing.tool === modelData; onClicked: drawing.tool = modelData }
            }
            Repeater {
                model: snip.editing ? drawing.colours : []
                Rectangle {
                    required property color modelData
                    implicitWidth: 24
                    implicitHeight: 24
                    radius: Math.min(Theme.radius, 12)
                    color: modelData
                    border { width: Qt.colorEqual(drawing.colour, modelData) ? 3 : 1; color: Qt.colorEqual(drawing.colour, modelData) ? Theme.accent : Theme.outline }
                    MouseArea { anchors.fill: parent; onClicked: drawing.colour = parent.modelData }
                }
            }
            Box { visible: snip.editing; implicitHeight: 28; text: drawing.thick ? "THICK" : "THIN"; tint: Theme.accentDim; onClicked: drawing.thick = !drawing.thick }
            Box { visible: snip.editing; implicitHeight: 28; text: "UNDO"; tint: Theme.accentDim; opacity: drawing.shapes.length ? 1 : 0.4; onClicked: drawing.undo() }
            Box { visible: snip.editing; implicitHeight: 28; text: "DONE"; on: true; onClicked: snip.take("edit") }
        }
    }
}
