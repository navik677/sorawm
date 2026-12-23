// Programs, and behind a prefix: `=` calculator, `;` clipboard, `:` emoji,
// `>` commands.
import Quickshell
import Quickshell.Io
import Quickshell.Widgets
import QtQuick

Drawer {
    id: launcher
    name: "launcher"
    edge: Look.launcher
    panelWidth: 560
    panelHeight: 28 + searchBar.height + (results.length ? Math.min(rows, results.length) * list.rowHeight + 10 : note.visible ? 40 : 0)

    /// The panel grows with the results up to this many.
    readonly property int rows: 8
    readonly property string mode: Object.values(Panels.modes).includes(search.text[0]) ? search.text[0] : ""
    readonly property string words: (mode ? search.text.slice(1) : search.text).trim().toLowerCase()
    property var clipboard: []
    property var emoji: []
    /// Desktop entry id -> number of starts; the most used come first.
    property var used: ({})

    readonly property var commands: [
        { text: "wallpaper", detail: "Choose a wallpaper", run: ["sora-wallpaper", "pick"] },
        { text: "random", detail: "Random wallpaper", run: ["sora-wallpaper", "random"] },
        { text: "settings", detail: "Look, display, input, shell, keys", act: () => Panels.settings = true },
        { text: "theme", detail: "Light or dark", act: () => Config.toggleTheme() },
        { text: "layout", detail: "Next tiling layout", run: [Sora.cli, "layout", "next"] },
        { text: "quiet", detail: "Do not disturb on/off", act: () => Notifications.silent = !Notifications.silent },
        { text: "overview", detail: "All workspaces and windows", run: [Sora.cli, "overview"] },
        { text: "screenshot", detail: "Choose a region or a window", act: () => Shots.begin("copy") },
        { text: "draw", detail: "Screenshot to draw on", act: () => Shots.begin("edit") },
        { text: "colour", detail: "Pick a colour from the screen", act: () => Shots.begin("colour") },
        { text: "text", detail: "Copy text out of a picture on the screen", act: () => Shots.begin("text") },
        { text: "record region", detail: "Record a part of the screen", act: () => Shots.begin("record") },
        { text: "record", detail: "Start or stop recording the screen", act: () => Recorder.toggle() },
        { text: "lock", detail: "Lock the session", run: [Sora.cli, "lock"] },
        { text: "session", detail: "Log out, reboot, power off", panel: "session" }
    ]

    // The first use reads all desktop files; do it before somebody waits for it.
    readonly property int installed: DesktopEntries.applications.values.length

    /// 0 for no match; the better the match, the higher.
    function score(text, wanted) {
        if (!wanted) return 1;
        const at = text.indexOf(wanted);
        if (at === 0) return 100;
        if (at > 0) return /[\s\-_.]/.test(text[at - 1]) ? 80 : 60;
        // Letters in this order, anywhere.
        let i = 0;
        for (const letter of text) if (letter === wanted[i]) i++;
        return i === wanted.length && wanted.length > 1 ? 20 : 0;
    }
    function rank(items, wanted, texts) {
        return items.map(item => {
            const [title, ...others] = texts(item);
            const best = Math.max(score(title.toLowerCase(), wanted), ...others.map(text => text.toLowerCase().includes(wanted) ? 30 : 0));
            return { item: item, score: best };
        }).filter(found => found.score > 0);
    }
    function calculate(text) {
        const names = ["sqrt", "sin", "cos", "tan", "log", "log2", "log10", "exp", "abs", "round", "floor", "ceil", "min", "max", "pi", "e"];
        const source = text.replace(/\^/g, "**");
        // Nothing but numbers, operators and these names is evaluated.
        if (!source || !/^[\d\s.,+\-*\/%()a-z]*$/.test(source)) return "";
        if ((source.match(/[a-z][a-z0-9]*/g) ?? []).some(word => !names.includes(word) && !/^e\d*$/.test(word))) return "";
        try {
            const value = Function(...names, "return (" + source + ")")(...names.map(name => name === "pi" ? Math.PI : name === "e" ? Math.E : Math[name]));
            return typeof value === "number" && Number.isFinite(value) ? String(Number(value.toPrecision(12))) : "";
        } catch (error) {
            return "";
        }
    }

    readonly property var results: {
        if (!open && shown === 0) return [];
        if (mode === "=") {
            const value = calculate(words);
            return value ? [{ text: value, detail: "Enter copies", copy: value }] : [];
        }
        if (mode === ";") return clipboard.filter(line => line.toLowerCase().includes(words)).slice(0, 60)
            .map(line => ({ text: line.slice(line.indexOf("\t") + 1), entry: line }));
        if (mode === ":") return emoji.filter(line => words.split(/\s+/).every(word => line.includes(word))).slice(0, 60)
            .map(line => { const at = line.indexOf(" "); return { text: line.slice(at + 1), symbol: line.slice(0, at), copy: line.slice(0, at) }; });
        if (mode === ">") return rank(commands, words, command => [command.text, command.detail]).map(found => found.item);
        return rank(DesktopEntries.applications.values.filter(app => !app.noDisplay), words,
                    app => [app.name, app.genericName ?? "", (app.keywords ?? []).join(" ")])
            .sort((a, b) => b.score - a.score || (used[b.item.id] ?? 0) - (used[a.item.id] ?? 0) || a.item.name.localeCompare(b.item.name))
            .slice(0, 60)
            .map(found => ({ text: found.item.name, detail: found.item.genericName || found.item.comment, icon: found.item.icon, app: found.item }));
    }

    function use(result) {
        if (!result) return;
        if (result.panel) { Panels.open(result.panel); return; }
        Panels.close();
        if (result.app) {
            used[result.app.id] = (used[result.app.id] ?? 0) + 1;
            history.setText(JSON.stringify(used));
            if (result.app.runInTerminal)
                Quickshell.execDetached({
                    command: ["sh", "-c", 'for t in kitty foot alacritty xterm; do command -v $t >/dev/null && exec $t -e "$@"; done', "sh"].concat(result.app.command),
                    workingDirectory: result.app.workingDirectory
                });
            else result.app.execute();
        } else if (result.entry) {
            Quickshell.execDetached(["sh", "-c", 'printf "%s" "$1" | cliphist decode | wl-copy', "sh", result.entry]);
        } else if (result.copy) {
            Quickshell.execDetached(["wl-copy", "--", result.copy]);
        } else if (result.act) {
            result.act();
        } else {
            Quickshell.execDetached(result.run);
        }
    }

    function begin() {
        search.text = Panels.query;
        list.currentIndex = 0;
        search.forceActiveFocus();
        clips.running = true;
    }
    onOpenChanged: if (open) begin()
    Connections {
        target: Panels
        function onQueryChanged() { if (launcher.open) launcher.begin(); }
    }

    FileView {
        id: history
        path: Quickshell.statePath("launcher.json")
        printErrors: false
        onLoaded: { try { launcher.used = JSON.parse(text()); } catch (error) { console.warn("launcher:", error); } }
    }
    FileView { path: Quickshell.shellPath("emoji.txt"); onLoaded: launcher.emoji = text().trim().split("\n") }
    Process {
        id: clips
        command: ["sh", "-c", "command -v cliphist >/dev/null && cliphist list | head -n 300"]
        stdout: StdioCollector { onStreamFinished: launcher.clipboard = text.split("\n").filter(line => line) }
    }

    ListView {
        id: list
        anchors { left: parent.left; right: parent.right; top: parent.top; bottom: searchBar.top; bottomMargin: 10 }
        clip: true
        model: launcher.results
        readonly property int rowHeight: 38
        boundsBehavior: Flickable.StopAtBounds
        highlightMoveDuration: Motion.quick
        highlightMoveVelocity: -1
        highlightResizeDuration: 0
        highlight: Rectangle { radius: Math.min(Theme.radius, 8); color: Theme.surface; border { width: 1; color: Theme.accent } }
        onModelChanged: currentIndex = 0
        delegate: Item {
            id: row
            required property var modelData
            required property int index
            readonly property bool selected: ListView.isCurrentItem
            width: list.width
            height: list.rowHeight
            IconImage {
                id: icon
                visible: !!row.modelData.app
                anchors { left: parent.left; leftMargin: 8; verticalCenter: parent.verticalCenter }
                implicitSize: 22
                source: visible ? Quickshell.iconPath(row.modelData.icon ?? "", true) || Quickshell.iconPath("application-x-executable", true) : ""
                asynchronous: true
            }
            Text {
                visible: !!row.modelData.symbol
                anchors.centerIn: icon
                text: row.modelData.symbol ?? ""
                font.pixelSize: 18
            }
            Label {
                id: name
                anchors { left: parent.left; leftMargin: icon.visible || row.modelData.symbol ? 40 : 10; verticalCenter: parent.verticalCenter }
                width: Math.min(implicitWidth, row.width - anchors.leftMargin - 10)
                text: row.modelData.text
                maximumLineCount: 1
                color: row.selected ? Theme.accent : Theme.foreground
                Behavior on color { Tint {} }
            }
            Label {
                anchors { left: name.right; leftMargin: 12; right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter }
                horizontalAlignment: Text.AlignRight
                text: row.modelData.detail ?? ""
                color: Theme.muted
                font { pixelSize: 12; bold: false }
            }
            MouseArea {
                anchors.fill: parent
                hoverEnabled: true
                // Not on enter: rows move under a resting pointer.
                onPositionChanged: list.currentIndex = row.index
                onClicked: launcher.use(row.modelData)
            }
        }
    }
    Label {
        id: note
        anchors { horizontalCenter: parent.horizontalCenter; bottom: searchBar.top; bottomMargin: 18 }
        visible: launcher.results.length === 0
        text: launcher.mode === "=" ? "Type a calculation, like 2^10 / 3" : "Nothing found"
        color: Theme.muted
    }
    Rectangle {
        id: searchBar
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        height: 34
        radius: Math.min(Theme.radius, height / 2)
        color: "transparent"
        border { width: 1; color: Theme.outline }
        Label { id: prompt; anchors { left: parent.left; leftMargin: 12; verticalCenter: parent.verticalCenter } text: launcher.mode ? "" : ">"; color: Theme.accent }
        TextInput {
            id: search
            anchors { left: prompt.right; leftMargin: launcher.mode ? 0 : 10; right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
            focus: true
            clip: true
            color: Theme.foreground
            selectionColor: Theme.accentDim
            font { family: Theme.font; pixelSize: 14; bold: true }
            Keys.onPressed: event => {
                const step = by => { if (list.count) list.currentIndex = ((list.currentIndex + by) % list.count + list.count) % list.count; };
                event.accepted = true;
                if (event.key === Qt.Key_Escape) Panels.close();
                else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) launcher.use(launcher.results[list.currentIndex]);
                else if ([Qt.Key_Up, Qt.Key_Backtab].includes(event.key)) step(-1);
                else if ([Qt.Key_Down, Qt.Key_Tab].includes(event.key)) step(1);
                else if (event.key === Qt.Key_PageUp) list.currentIndex = Math.max(0, list.currentIndex - launcher.rows);
                else if (event.key === Qt.Key_PageDown) list.currentIndex = Math.min(list.count - 1, list.currentIndex + launcher.rows);
                else event.accepted = false;
            }
            Label { visible: !search.text; text: "Search   = calc   ; clipboard   : emoji   > commands"; color: Theme.muted; width: parent.width; font { pixelSize: 14; bold: false } }
        }
    }
}
