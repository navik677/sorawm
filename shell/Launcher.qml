// Programs, and behind a prefix: `=` calculator, `;` clipboard, `:` emoji,
// `>` commands, `?` web search, `@` translation.
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Widgets
import QtQuick

Drawer {
    id: launcher
    name: "launcher"
    edge: Look.launcher
    panelWidth: 560
    panelHeight: 28 + searchBar.height + (results.length ? results.slice(0, rows).reduce((sum, result) => sum + (result.picture ? list.pictureHeight : list.rowHeight), 0) + 10 : note.visible ? 40 : 0)

    /// The panel grows with the results up to this many.
    readonly property int rows: 8
    readonly property string mode: Object.values(Panels.modes).includes(search.text[0]) ? search.text[0] : ""
    readonly property string typed: (mode ? search.text.slice(1) : search.text).trim()
    readonly property string words: typed.toLowerCase()
    /// Pictures of the clipboard history, only for this session.
    readonly property string pictures: Shots.runtime + "/sora-clips"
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
        { text: "to do", detail: "To-do list, notes, timer", act: () => Panels.open("desk") },
        { text: "chat", detail: "Ask a language model", act: () => Panels.open("chat") },
        { text: "timer", detail: "25 minutes", act: () => Desk.start(25) },
        { text: "keys", detail: "All key combinations", act: () => Panels.open("keys") },
        { text: "song", detail: "Which song is playing", act: () => Songs.possible ? Songs.listen() : System.tell("Songs", "This needs songrec") },
        { text: "keyboard", detail: "On-screen keyboard", act: () => { if (!Osk.toggle()) System.tell("On-screen keyboard", "This needs wvkbd"); } },
        { text: "bar", detail: "Hide or show the bar", act: () => Panels.barFlipped = !Panels.barFlipped },
        { text: "record", detail: "Start or stop recording the screen", act: () => Recorder.toggle() },
        { text: "wipe clipboard", detail: "Forget everything copied", run: ["sh", "-c", 'cliphist wipe; rm -rf -- "$1"', "sh", pictures] },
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
        if (mode === ";") return clipboard.filter(line => line.toLowerCase().includes(words)).slice(0, 60).map(line => {
            const at = line.indexOf("\t"), text = line.slice(at + 1);
            const picture = text.match(/^\[\[ binary data (.+) (png|jpe?g|webp|bmp|gif) (\d+)x(\d+) \]\]$/);
            return { text: picture ? picture[3] + " × " + picture[4] : text, detail: picture ? picture[1] : "", entry: line, picture: picture ? line.slice(0, at) : "" };
        });
        if (mode === "@") {
            if (!typed || !Translator.possible) return [];
            if (Translator.source !== typed) return [{ text: "Translate to " + Translator.language, detail: "Enter", ask: typed }];
            if (Translator.busy) return [{ text: "…", detail: "Translating" }];
            return Translator.answer ? [{ text: Translator.answer, detail: "Enter copies", copy: Translator.answer }] : [{ text: Translator.problem, detail: "Enter: again", ask: typed }];
        }
        if (mode === "?") return words ? [web(typed)] : [];
        if (mode === ":") return emoji.filter(line => words.split(/\s+/).every(word => line.includes(word))).slice(0, 60)
            .map(line => { const at = line.indexOf(" "); return { text: line.slice(at + 1), symbol: line.slice(0, at), copy: line.slice(0, at) }; });
        if (mode === ">") return rank(commands, words, command => [command.text, command.detail]).map(found => found.item);
        const apps = DesktopEntries.applications.values.filter(app => !app.noDisplay);
        const found = rank(apps, words, app => [app.name, app.genericName ?? "", (app.keywords ?? []).join(" ")])
            .sort((a, b) => b.score - a.score || (used[b.item.id] ?? 0) - (used[a.item.id] ?? 0) || a.item.name.localeCompare(b.item.name))
            .slice(0, 60)
            .map(found => ({ text: found.item.name, detail: found.item.genericName || found.item.comment, icon: found.item.icon, app: found.item, score: found.score }));
        if (!words) return found;
        const sum = /\d\s*[-+*\/^%]\s*[\d(.]/.test(words) ? calculate(words) : "";
        const windows = rank(ToplevelManager.toplevels.values, words, window => [window.title, window.appId]).sort((a, b) => b.score - a.score).slice(0, 5)
            .map(found => ({ text: found.item.title || found.item.appId, detail: "Open window", icon: DesktopEntries.heuristicLookup(found.item.appId)?.icon ?? found.item.appId, window: found.item, score: found.score }));
        // What a program offers besides starting it: "New private window".
        const extras = apps.reduce((all, app) => all.concat((app.actions ?? []).map(action => ({ action: action, app: app }))), []);
        const actions = rank(extras, words, extra => [extra.action.name, extra.app.name]).sort((a, b) => b.score - a.score).slice(0, 6)
            .map(found => ({ text: found.item.action.name, detail: found.item.app.name, icon: found.item.action.icon || found.item.app.icon, act: () => found.item.action.execute(), score: found.score - 5 }));
        const own = rank(commands, words, command => [command.text]).filter(found => found.score >= 80).map(found => Object.assign({ score: 10 }, found.item));
        return (sum ? [{ text: sum, detail: "Enter copies", copy: sum }] : [])
            // Stable: programs before windows before actions with the same score.
            .concat(found.concat(windows, actions, own).sort((a, b) => b.score - a.score).slice(0, 60), web(typed));
    }

    /// The address with %s for the words; empty: no web search.
    readonly property string engine: Theme.settings["shell.search"] ?? "https://duckduckgo.com/?q=%s"
    function web(text) {
        if (/^https?:\/\/\S+$/i.test(text) || /^[a-z0-9-]+(\.[a-z0-9-]+)*\.[a-z]{2,}(\/\S*)?$/i.test(text))
            return [{ text: text, detail: "Open in the browser", icon: "web-browser", run: ["xdg-open", /^https?:/i.test(text) ? text : "https://" + text] }];
        return engine.includes("%s") ? [{ text: text, detail: "Search the web", icon: "web-browser", run: ["xdg-open", engine.replace("%s", () => encodeURIComponent(text))] }] : [];
    }
    /// Takes an entry out of the clipboard history.
    function forget(result) {
        if (!result?.entry) return;
        Quickshell.execDetached(["sh", "-c", 'printf "%s\n" "$1" | cliphist delete; [ -z "$2" ] || rm -f -- "$2"', "sh", result.entry, result.picture ? pictures + "/" + result.picture : ""]);
        const at = list.currentIndex;
        clipboard = clipboard.filter(line => line !== result.entry);
        list.currentIndex = Math.min(at, list.count - 1);
    }

    function use(result) {
        if (!result) return;
        if (result.ask) { Translator.ask(result.ask); return; }
        if (mode === "@" && !result.copy) return;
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
        } else if (result.window) {
            result.window.activate();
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
        readonly property int pictureHeight: 96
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
            height: modelData.picture ? list.pictureHeight : list.rowHeight
            /// The picture of a clipboard entry, written to a file of our own.
            Image {
                id: picture
                readonly property string file: row.modelData.picture ? launcher.pictures + "/" + row.modelData.picture : ""
                visible: file !== ""
                anchors { left: parent.left; leftMargin: 10; verticalCenter: parent.verticalCenter }
                width: 200
                height: parent.height - 12
                fillMode: Image.PreserveAspectFit
                horizontalAlignment: Image.AlignLeft
                sourceSize: Qt.size(400, 200)
                asynchronous: true
                cache: false
                Process {
                    running: picture.visible
                    command: ["sh", "-c", 'umask 077; mkdir -p "$1" && { [ -s "$1/$2" ] || cliphist decode "$2" >"$1/$2"; }', "sh", launcher.pictures, row.modelData.picture ?? ""]
                    onExited: code => { if (!code) picture.source = "file://" + picture.file; }
                }
            }
            IconImage {
                id: icon
                visible: !!row.modelData.icon || !!row.modelData.app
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
                anchors { left: parent.left; leftMargin: picture.visible ? 222 : icon.visible || row.modelData.symbol ? 40 : 10; verticalCenter: parent.verticalCenter }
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
        text: launcher.mode === "=" ? "Type a calculation, like 2^10 / 3" : launcher.mode === "?" ? "Type what to search for" : launcher.mode === "@" ? (Translator.possible ? "Type what to translate" : "Needs translate-shell, or a model for the chat") : "Nothing found"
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
                else if (event.key === Qt.Key_Delete && launcher.mode === ";" && search.cursorPosition === search.text.length) launcher.forget(launcher.results[list.currentIndex]);
                else if (event.key === Qt.Key_PageUp) list.currentIndex = Math.max(0, list.currentIndex - launcher.rows);
                else if (event.key === Qt.Key_PageDown) list.currentIndex = Math.min(list.count - 1, list.currentIndex + launcher.rows);
                else event.accepted = false;
            }
            Label { visible: !search.text; text: "Search   = calc   ; clipboard   : emoji   > commands   ? web   @ translate"; color: Theme.muted; width: parent.width; font { pixelSize: 14; bold: false } }
        }
    }
}
