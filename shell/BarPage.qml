// Settings: the bar and what is on it, and where popups appear.
import QtQuick
import QtQuick.Layouts

ColumnLayout {
    id: page
    spacing: 12

    component Pick: Choice {
        required property string key
        property var names: []
        property string now: ""
        options: names.map(name => ({ text: name.toUpperCase().replace("-", " "), value: name }))
        value: now
        onChosen: value => Config.set(key, value)
    }
    /// Takes a module to a place in a group; without a group it leaves the bar.
    function place(name, group, index) {
        for (const other of Look.groups) {
            const old = Look.order[other], list = old.filter(entry => entry !== name);
            if (other === group) list.splice(Math.max(0, Math.min(list.length, index)), 0, name);
            if (list.join(" ") !== old.join(" ")) Config.set("shell.bar." + other, list.join(" "));
        }
    }

    Card {
        title: "BAR"
        Setting { name: "Bar"; keys: ["shell.bar.enabled"]; Toggle { key: "shell.bar.enabled" } }
        Setting { name: "Position"; keys: ["shell.bar.position"]; Pick { key: "shell.bar.position"; names: Look.positions; now: Look.position } }
        Setting { name: "Style"; keys: ["shell.bar.style"]; Pick { key: "shell.bar.style"; names: Look.styles; now: Look.style } }
        Setting { name: "Labels"; detail: "Icons need a Nerd Font"; keys: ["shell.bar.labels"]; Pick { key: "shell.bar.labels"; names: Look.labelings; now: Look.labels } }
        Setting { name: "Workspaces"; keys: ["shell.bar.workspaces"]; Pick { key: "shell.bar.workspaces"; names: Look.workspaceStyles; now: Look.workspaces } }
        Setting { name: "Workspaces always shown"; keys: ["shell.bar.workspaces_shown"]; Slide { key: "shell.bar.workspaces_shown"; to: Math.max(1, Sora.count) } }
        Setting { name: "Thickness"; keys: ["shell.bar.size"]; Slide { key: "shell.bar.size"; from: 20; to: 72; fallback: 28; unit: " px" } }
        Setting { name: "Text size"; keys: ["shell.bar.font_size"]; Slide { key: "shell.bar.font_size"; from: 9; to: 22; fallback: 13; unit: " px" } }
        Setting { name: "Distance to the edge"; detail: "More than 0 lets it float"; keys: ["shell.bar.margin"]; Slide { key: "shell.bar.margin"; to: 48; unit: " px" } }
        Setting { name: "Space between items"; keys: ["shell.bar.spacing"]; Slide { key: "shell.bar.spacing"; to: 32; fallback: 4; unit: " px" } }
        Setting { visible: Look.style === "solid" || Look.style === "islands"; name: "Opacity"; keys: ["shell.bar.opacity"]; Slide { key: "shell.bar.opacity"; to: 1; step: 0.01; fallback: 0.94 } }
        Setting {
            name: "Clock"
            keys: ["shell.bar.clock"]
            Choice {
                options: [{ text: "18:05", value: "HH:mm" }, { text: "18:05:09", value: "HH:mm:ss" }, { text: "6:05 PM", value: "h:mm AP" }]
                value: Look.clock
                onChosen: value => Config.set("shell.bar.clock", value)
            }
        }
        Setting {
            name: "Date"
            keys: ["shell.bar.date"]
            Choice {
                options: [{ text: "TUE 22 DEC", value: "ddd dd MMM" }, { text: "22.12", value: "dd.MM" }, { text: "22.12.2026", value: "dd.MM.yyyy" }, { text: "2026-12-22", value: "yyyy-MM-dd" }]
                value: Look.date
                onChosen: value => Config.set("shell.bar.date", value)
            }
        }
    }
    Card {
        title: "DOCK"
        Setting { name: "Dock"; detail: "AUTO: at the lower edge"; keys: ["shell.dock.show"]; Pick { key: "shell.dock.show"; names: Look.docks; now: Look.dock } }
        Setting { visible: Look.dock !== "never"; name: "Size"; keys: ["shell.dock.size"]; Slide { key: "shell.dock.size"; from: 24; to: 96; fallback: 40; unit: " px" } }
        Setting { visible: Look.dock !== "never"; name: "Pinned programs"; detail: "Right click in the dock pins"; keys: ["shell.dock.pinned"]; Field { value: Config.value("shell.dock.pinned", ""); hint: "firefox foot"; onAccepted: text => Config.set("shell.dock.pinned", text) } }
    }
    Card {
        title: "WHAT IS ON IT"
        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            Repeater {
                model: Look.groups
                ColumnLayout {
                    id: group
                    required property string modelData
                    required property int index
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    Layout.alignment: Qt.AlignTop
                    spacing: 4
                    Label { text: (Look.vertical ? ["TOP", "MIDDLE", "BOTTOM"] : ["LEFT", "MIDDLE", "RIGHT"])[group.index]; color: Theme.muted; font.pixelSize: 11 }
                    Repeater {
                        model: Look.order[group.modelData]
                        Rectangle {
                            id: entry
                            required property string modelData
                            required property int index
                            component Tool: Box { flat: true; implicitWidth: 22; padding: 1; tint: Theme.accent }
                            Layout.fillWidth: true
                            implicitHeight: 26
                            radius: Math.min(Theme.radius, 8)
                            color: over.hovered ? Theme.surface : "transparent"
                            border { width: 1; color: Theme.outline }
                            HoverHandler { id: over }
                            Label { anchors { left: parent.left; leftMargin: 8; right: tools.left; verticalCenter: parent.verticalCenter } text: Look.modules[entry.modelData]; font { pixelSize: 12; bold: false } }
                            Row {
                                id: tools
                                anchors { right: parent.right; rightMargin: 2; verticalCenter: parent.verticalCenter }
                                Tool { visible: group.index > 0; text: "←"; onClicked: page.place(entry.modelData, Look.groups[group.index - 1], 99) }
                                Tool { text: "↑"; onClicked: page.place(entry.modelData, group.modelData, entry.index - 1) }
                                Tool { text: "↓"; onClicked: page.place(entry.modelData, group.modelData, entry.index + 1) }
                                Tool { visible: group.index < 2; text: "→"; onClicked: page.place(entry.modelData, Look.groups[group.index + 1], 0) }
                                Tool { text: "×"; tint: Theme.alert; onClicked: page.place(entry.modelData, "", 0) }
                            }
                        }
                    }
                }
            }
        }
        Label { visible: rest.count > 0; text: "NOT SHOWN: A CLICK ADDS IT"; color: Theme.muted; font.pixelSize: 11 }
        Flow {
            Layout.fillWidth: true
            spacing: 6
            Repeater {
                id: rest
                model: Object.keys(Look.modules).filter(name => !Look.groups.some(group => Look.order[group].includes(name)))
                Box { required property string modelData; text: "+ " + Look.modules[modelData]; tint: Theme.accentDim; onClicked: page.place(modelData, "right", 0) }
            }
        }
        Setting { name: "Order"; keys: Look.groups.map(group => "shell.bar." + group); Label { text: keys.some(key => Config.changed(key)) ? "Changed" : "As in config.toml"; color: Theme.muted; font.bold: false; readonly property var keys: Look.groups.map(group => "shell.bar." + group) } }
    }
    Card {
        title: "WALLPAPER"
        Setting { name: "Clock on it"; detail: "With date and weather"; keys: ["shell.desktop_clock"]; Pick { key: "shell.desktop_clock"; names: Look.desktops; now: Look.desktop } }
    }
    Card {
        title: "POPUPS"
        Setting { name: "Notifications"; keys: ["shell.notifications"]; Pick { key: "shell.notifications"; names: Look.corners; now: Look.notifications } }
        Setting { name: "Volume, brightness…"; keys: ["shell.osd"]; Pick { key: "shell.osd"; names: ["top", "bottom"]; now: Look.osd } }
        Setting { name: "Launcher"; keys: ["shell.launcher"]; Pick { key: "shell.launcher"; names: ["top", "center", "bottom"]; now: Look.launcher } }
    }
}
