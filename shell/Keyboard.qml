// All key combinations at a glance; typing searches.
import QtQuick
import QtQuick.Layouts

Drawer {
    id: sheet
    name: "keys"
    edge: "center"
    readonly property int columns: Math.max(1, Math.min(3, Math.floor((screen?.width ?? 1920) / 420)))
    panelWidth: columns * 370 + 28
    panelHeight: head.height + 10 + grid.height + 28

    onOpenChanged: {
        Config.watched = open || Panels.settings;
        search.text = "";
        if (open) search.forceActiveFocus();
    }

    function group(bind) {
        if (/workspace|special|overview/.test(bind.does)) return "WORKSPACES";
        if (bind.action !== "spawn") return "WINDOWS";
        return bind.combination.includes("+") || bind.combination === "print" ? "PROGRAMS AND PANELS" : "MEDIA KEYS";
    }
    /// Rows of a table: headings and binds. Ten workspaces are one row.
    readonly property var rows: {
        const wanted = search.text.trim().toLowerCase(), groups = {}, numbers = {};
        for (const bind of Config.binds) {
            const text = Config.explain(bind);
            if (!(bind.combination + " " + text).toLowerCase().includes(wanted)) continue;
            const row = { keys: bind.combination, text: text };
            const name = group(bind), list = groups[name] ?? [];
            groups[name] = list;
            const digit = bind.combination.match(/^(.*\+)\d$/), place = text.match(/^(.*orkspace) \d+$/);
            if (digit && place && !wanted) {
                const first = numbers[digit[1] + place[1]];
                if (first) { first.last = bind.combination.slice(-1); first.text = place[1] + " 1, 2, 3 …"; continue; }
                numbers[digit[1] + place[1]] = row;
            }
            list.push(row);
        }
        return ["PROGRAMS AND PANELS", "WINDOWS", "WORKSPACES", "MEDIA KEYS"].filter(name => groups[name])
            .reduce((all, name) => all.concat({ title: name }, groups[name]), []);
    }
    /// So many rows go into a column.
    readonly property int most: Math.ceil(rows.length / columns)

    Rectangle {
        id: head
        anchors { left: parent.left; right: parent.right; top: parent.top }
        height: 34
        radius: Math.min(Theme.radius, height / 2)
        color: "transparent"
        border { width: 1; color: Theme.outline }
        TextInput {
            id: search
            anchors { fill: parent; leftMargin: 12; rightMargin: 12 }
            verticalAlignment: TextInput.AlignVCenter
            clip: true
            focus: true
            color: Theme.foreground
            selectionColor: Theme.accentDim
            font { family: Theme.font; pixelSize: 14; bold: true }
            Label { visible: !search.text; anchors.verticalCenter: parent.verticalCenter; text: "Search the keys. They are changed in the settings."; color: Theme.muted; font { pixelSize: 14; bold: false } }
        }
    }
    Flickable {
        anchors { left: parent.left; right: parent.right; top: head.bottom; topMargin: 10; bottom: parent.bottom }
        contentHeight: grid.height
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        Row {
            id: grid
            width: parent.width
            Repeater {
                model: sheet.columns
                Column {
                    id: column
                    required property int index
                    width: grid.width / sheet.columns
                    Repeater {
                        model: sheet.rows.slice(column.index * sheet.most, (column.index + 1) * sheet.most)
                        Item {
                            id: row
                            required property var modelData
                            readonly property bool heading: !!modelData.title
                            width: column.width - 16
                            height: 26
                            Label { visible: row.heading; anchors { left: parent.left; bottom: parent.bottom; bottomMargin: 4 } text: row.modelData.title ?? ""; color: Theme.muted; font.pixelSize: 12 }
                            Row {
                                id: caps
                                visible: !row.heading
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 4
                                Repeater {
                                    model: (row.modelData.keys ?? "").split("+").filter(key => key)
                                    Box {
                                        required property string modelData
                                        required property int index
                                        button: false
                                        implicitHeight: 20
                                        text: modelData.toUpperCase() + (row.modelData.last && index === row.modelData.keys.split("+").length - 1 ? "–" + row.modelData.last : "")
                                        tint: Theme.accentDim
                                        label.font.pixelSize: 11
                                    }
                                }
                            }
                            Label {
                                visible: !row.heading
                                anchors { left: caps.right; leftMargin: 10; right: parent.right; verticalCenter: parent.verticalCenter }
                                horizontalAlignment: Text.AlignRight
                                text: row.modelData.text ?? ""
                                maximumLineCount: 1
                                font { pixelSize: 12; bold: false }
                            }
                        }
                    }
                }
            }
        }
    }
    Label { anchors.centerIn: parent; visible: sheet.rows.length === 0 && Config.binds.length > 0; text: "Nothing found"; color: Theme.muted }
}
