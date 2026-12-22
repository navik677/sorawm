// The right sidebar: switches, sliders, networks, devices and notifications.
import Quickshell
import Quickshell.Bluetooth
import Quickshell.Networking
import Quickshell.Services.Notifications
import QtQuick
import QtQuick.Layouts

Drawer {
    id: sidebar
    name: "sidebar"
    edge: "right"
    panelWidth: 380

    /// Unfolded list: "wifi", "bluetooth", "sound" or none.
    property string list: ""
    /// Network that waits for its password.
    property string asking: ""
    readonly property BluetoothAdapter adapter: Bluetooth.defaultAdapter
    onOpenChanged: if (!open) { list = ""; asking = ""; }

    readonly property var networks: (System.wifi?.networks.values ?? []).slice()
        .sort((a, b) => b.connected - a.connected || b.known - a.known || b.signalStrength - a.signalStrength).slice(0, 8)
    readonly property var devices: (adapter?.devices.values ?? []).filter(device => device.paired || device.name)
        .sort((a, b) => b.connected - a.connected || b.paired - a.paired || a.name.localeCompare(b.name)).slice(0, 8)

    // Scanning costs power: only while somebody looks at the list.
    Binding { target: System.wifi; when: !!System.wifi && sidebar.list === "wifi"; property: "scannerEnabled"; value: true }
    Binding { target: sidebar.adapter; when: !!sidebar.adapter && sidebar.adapter.enabled && sidebar.list === "bluetooth"; property: "discovering"; value: true }

    component Switch: Rectangle {
        id: tile
        property string name: ""
        property string detail: ""
        property bool on: false
        /// Name of the list it unfolds.
        property string unfolds: ""
        signal toggled
        Layout.fillWidth: true
        Layout.preferredWidth: 1
        implicitHeight: 48
        radius: Theme.radius
        color: on ? Theme.accent : area.containsMouse ? Theme.surface : "transparent"
        border { width: 1; color: on ? Theme.accent : Theme.outline }
        Behavior on color { Tint {} }
        Behavior on border.color { Tint {} }
        Column {
            anchors { left: parent.left; leftMargin: 10; right: fold.visible ? fold.left : parent.right; rightMargin: 6; verticalCenter: parent.verticalCenter }
            Label { text: tile.name; color: tile.on ? Theme.background : Theme.accent }
            Label { width: parent.width; text: tile.detail; color: tile.on ? Theme.background : Theme.muted; font { pixelSize: 11; bold: false } }
        }
        MouseArea { id: area; anchors.fill: parent; hoverEnabled: true; onClicked: tile.toggled() }
        Box {
            id: fold
            visible: tile.unfolds !== ""
            anchors { right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter }
            text: sidebar.list === tile.unfolds ? "-" : "+"
            tint: tile.on ? Theme.foreground : Theme.accent
            onClicked: sidebar.list = sidebar.list === tile.unfolds ? "" : tile.unfolds
        }
    }
    component Entry: Rectangle {
        id: entry
        property string name: ""
        property string detail: ""
        property bool active: false
        signal chosen(var mouse)
        Layout.fillWidth: true
        implicitHeight: 28
        radius: Math.min(Theme.radius, 8)
        color: over.containsMouse ? Theme.surface : "transparent"
        Behavior on color { Tint {} }
        Label { anchors { left: parent.left; leftMargin: 8; right: info.left; rightMargin: 8; verticalCenter: parent.verticalCenter } text: entry.name; color: entry.active ? Theme.accent : Theme.foreground }
        Label { id: info; anchors { right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter } text: entry.detail; color: Theme.muted; font { pixelSize: 12; bold: false } }
        MouseArea { id: over; anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.LeftButton | Qt.RightButton; onClicked: mouse => entry.chosen(mouse) }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 10

        GridLayout {
            Layout.fillWidth: true
            columns: 2
            columnSpacing: 8
            rowSpacing: 8
            Switch {
                visible: !!System.wifi
                name: "WI-FI"
                detail: !Networking.wifiEnabled ? "Off" : System.network || "Not connected"
                on: Networking.wifiEnabled
                unfolds: "wifi"
                onToggled: Networking.wifiEnabled = !Networking.wifiEnabled
            }
            Switch {
                visible: !!sidebar.adapter
                name: "BLUETOOTH"
                detail: !on ? "Off" : sidebar.adapter.devices.values.find(device => device.connected)?.name ?? "On"
                on: sidebar.adapter?.enabled ?? false
                unfolds: "bluetooth"
                onToggled: sidebar.adapter.enabled = !sidebar.adapter.enabled
            }
            Switch {
                name: "NIGHT LIGHT"
                detail: Sora.nightMode === "auto" ? (on ? "On until morning" : "On in the evening") : on ? "Warm colours" : "Off"
                on: Sora.night
                onToggled: Sora.call("nightlight", "toggle")
            }
            Switch {
                name: "POWER"
                detail: ({ PowerSaver: "Saver", Balanced: "Balanced", Performance: "Performance" })[System.profile] ?? System.profile
                on: System.profile === "Performance"
                onToggled: System.nextProfile()
            }
        }
        GridLayout {
            Layout.fillWidth: true
            columns: 3
            columnSpacing: 8
            rowSpacing: 8
            component Small: Box { Layout.fillWidth: true; Layout.preferredWidth: 1; implicitHeight: 28 }
            Small { text: "QUIET"; on: Notifications.silent; onClicked: Notifications.silent = !Notifications.silent }
            Small { text: "AWAKE"; on: Sora.awake; onClicked: Sora.call("awake", "toggle") }
            Small { text: "GAME"; on: Sora.game; onClicked: Sora.call("gamemode", "toggle") }
            Small { visible: !!System.input; text: System.input?.muted ? "MIC OFF" : "MIC"; on: !(System.input?.muted ?? true); onClicked: System.input.muted = !System.input.muted }
            Small { visible: !!System.wifi || !!sidebar.adapter; text: "AIRPLANE"; on: System.airplane; onClicked: System.setAirplane(!System.airplane) }
            Small { text: "SNIP"; onClicked: Shots.begin("copy") }
            Small { text: "COLOUR"; onClicked: Shots.begin("colour") }
            Small { visible: Recorder.available; text: Recorder.running ? "STOP" : "RECORD"; on: Recorder.running; tint: on ? Theme.alert : Theme.accent; onClicked: Recorder.running ? Recorder.stop() : Shots.begin("record") }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            Label { Layout.preferredWidth: 46; text: "THEME"; color: Theme.accent }
            Repeater {
                model: ["light", "dark", "auto"]
                Box {
                    required property string modelData
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    implicitHeight: 26
                    text: modelData.toUpperCase()
                    on: Sora.themeMode === modelData
                    onClicked: Config.set("appearance.theme_mode", modelData)
                }
            }
            Box { implicitHeight: 26; text: "SETTINGS"; onClicked: { Panels.close(); Panels.settings = true; } }
        }

        Fold {
            open: sidebar.list === "wifi"
            Card {
                title: "NETWORKS"
                spacing: 2
                Label { visible: sidebar.networks.length === 0; text: Networking.wifiEnabled ? "Searching…" : "Wi-Fi is off"; color: Theme.muted }
                Repeater {
                    model: ScriptModel { values: sidebar.networks }
                    ColumnLayout {
                        id: network
                        required property var modelData
                        readonly property bool open: modelData.security === WifiSecurityType.Open || modelData.security === WifiSecurityType.Owe
                        Layout.fillWidth: true
                        spacing: 4
                        Entry {
                            name: network.modelData.name
                            active: network.modelData.connected
                            detail: network.modelData.stateChanging ? "…" : (network.modelData.connected ? "connected  " : network.modelData.known ? "saved  " : network.open ? "open  " : "") + Math.round(network.modelData.signalStrength * 100) + "%"
                            onChosen: {
                                const it = network.modelData;
                                if (it.connected) it.disconnect();
                                else if (it.known || network.open) it.connect();
                                else {
                                    // Typing needs the keyboard, and the panel must not close.
                                    Panels.pinned = true;
                                    sidebar.asking = sidebar.asking === it.name ? "" : it.name;
                                }
                            }
                        }
                        Rectangle {
                            visible: sidebar.asking === network.modelData.name
                            onVisibleChanged: if (visible) password.forceActiveFocus()
                            Layout.fillWidth: true
                            implicitHeight: 28
                            radius: Math.min(Theme.radius, 8)
                            color: "transparent"
                            border { width: 1; color: Theme.accent }
                            TextInput {
                                id: password
                                anchors { fill: parent; leftMargin: 8; rightMargin: 8 }
                                verticalAlignment: TextInput.AlignVCenter
                                echoMode: TextInput.Password
                                clip: true
                                color: Theme.foreground
                                font { family: Theme.font; pixelSize: 13 }
                                onAccepted: if (text) { network.modelData.connectWithPsk(text); text = ""; sidebar.asking = ""; }
                                Keys.onEscapePressed: { text = ""; sidebar.asking = ""; }
                                Label { visible: !password.text; anchors.verticalCenter: parent.verticalCenter; text: "Password, then Enter"; color: Theme.muted; font.bold: false }
                            }
                        }
                    }
                }
            }
        }
        Fold {
            open: sidebar.list === "bluetooth"
            Card {
                title: "DEVICES"
                spacing: 2
                Label { visible: sidebar.devices.length === 0; text: sidebar.adapter?.enabled ? "Searching…" : "Bluetooth is off"; color: Theme.muted }
                Repeater {
                    model: ScriptModel { values: sidebar.devices }
                    Entry {
                        required property BluetoothDevice modelData
                        name: modelData.name
                        active: modelData.connected
                        detail: modelData.pairing || [BluetoothDeviceState.Connecting, BluetoothDeviceState.Disconnecting].includes(modelData.state) ? "…"
                            : modelData.connected ? (modelData.batteryAvailable ? Math.round(modelData.battery * 100) + "%" : "connected") : modelData.paired ? "saved" : "new"
                        onChosen: {
                            if (modelData.connected) modelData.disconnect();
                            else if (modelData.paired) modelData.connect();
                            else modelData.pair();
                        }
                    }
                }
            }
        }

        Card {
            visible: !!System.output || !!System.input || System.brightness >= 0
            Meter {
                visible: !!System.output
                name: "VOL"
                interactive: true
                value: System.output?.volume ?? 0
                text: System.output?.muted ? "muted" : Math.round(value * 100) + "%"
                warn: System.output?.muted ?? false
                onMoved: value => System.setVolume(System.output, value)
                onNameClicked: System.output.muted = !System.output.muted
            }
            Meter {
                visible: !!System.input
                name: "MIC"
                interactive: true
                value: System.input?.volume ?? 0
                text: System.input?.muted ? "muted" : Math.round(value * 100) + "%"
                warn: System.input?.muted ?? false
                onMoved: value => System.setVolume(System.input, value)
                onNameClicked: System.input.muted = !System.input.muted
            }
            Meter {
                visible: System.brightness >= 0
                name: "BRI"
                interactive: true
                value: Math.max(0, System.brightness)
                onMoved: value => System.setBrightness(value)
            }
            Fold {
                open: sidebar.list === "sound"
                spacing: 8
                Loader { Layout.fillWidth: true; active: parent.parent.visible; sourceComponent: Mixer {} }
            }
            Box {
                visible: !!System.output || !!System.input
                Layout.fillWidth: true
                text: sidebar.list === "sound" ? "- LESS" : "+ PROGRAMS AND DEVICES"
                flat: true
                tint: Theme.accentDim
                onClicked: sidebar.list = sidebar.list === "sound" ? "" : "sound"
            }
        }

        RowLayout {
            Layout.fillWidth: true
            // As high as with the button, which is not always there.
            Layout.preferredHeight: 22
            Label { Layout.fillWidth: true; text: "NOTIFICATIONS"; color: Theme.muted; font.pixelSize: 12 }
            Box { visible: Notifications.all.length > 0; text: "CLEAR"; onClicked: Notifications.clear() }
        }
        Cards {
            id: messages
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            /// Programs whose messages are all shown.
            property var unfolded: []
            model: ScriptModel {
                values: Notifications.groups.reduce((rows, group) => rows.concat(messages.unfolded.includes(group.app) ? group.entries : group.entries[0]), [])
            }
            delegate: NotificationCard {
                id: message
                required property var modelData
                readonly property var group: Notifications.groups.find(group => group.entries[0] === modelData) ?? null
                readonly property bool unfolded: messages.unfolded.includes(group?.app)
                notification: modelData
                width: ListView.view?.width ?? 0
                more: !group || group.entries.length < 2 ? 0 : unfolded ? -1 : group.entries.length - 1
                onDismissed: Notifications.dismiss(modelData)
                onUnfold: messages.unfolded = unfolded ? messages.unfolded.filter(app => app !== group.app) : messages.unfolded.concat(group.app)
                onClearGroup: group.entries.slice().forEach(entry => Notifications.dismiss(entry))
            }
            Label { parent: messages; anchors.centerIn: parent; opacity: messages.count ? 0 : 1; text: "Nothing new"; color: Theme.muted; Behavior on opacity { NumberAnimation { duration: Motion.leave } } }
        }
    }
}
