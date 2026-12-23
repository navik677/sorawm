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

    /// Unfolded list: "wifi", "bluetooth", "vpn", "sound" or none.
    property string list: ""
    /// Network that waits for its password.
    property string asking: ""
    readonly property BluetoothAdapter adapter: Bluetooth.defaultAdapter
    onOpenChanged: if (open) { System.readVpns(); Displays.look(); } else { list = ""; asking = ""; }
    readonly property var vpn: System.vpns.find(vpn => vpn.active) ?? null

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
        /// Saved: has a button that forgets it, on the second click.
        property bool saved: false
        property bool sure: false
        signal chosen(var mouse)
        signal forgotten
        Layout.fillWidth: true
        implicitHeight: 28
        radius: Math.min(Theme.radius, 8)
        color: over.containsMouse ? Theme.surface : "transparent"
        Behavior on color { Tint {} }
        Label { anchors { left: parent.left; leftMargin: 8; right: info.left; rightMargin: 8; verticalCenter: parent.verticalCenter } text: entry.name; color: entry.active ? Theme.accent : Theme.foreground }
        Timer { running: entry.sure; interval: 4000; onTriggered: entry.sure = false }
        Label { id: info; anchors { right: parent.right; rightMargin: entry.saved ? forget.width + 12 : 8; verticalCenter: parent.verticalCenter } text: entry.detail; color: Theme.muted; font { pixelSize: 12; bold: false } }
        MouseArea { id: over; anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.LeftButton | Qt.RightButton; onClicked: mouse => entry.chosen(mouse) }
        Box {
            id: forget
            visible: entry.saved
            anchors { right: parent.right; rightMargin: 4; verticalCenter: parent.verticalCenter }
            implicitHeight: 20
            text: entry.sure ? "FORGET?" : "×"
            flat: !entry.sure
            tint: entry.sure ? Theme.alert : Theme.muted
            onClicked: { if (entry.sure) entry.forgotten(); entry.sure = !entry.sure; }
        }
    }
    component Secret: Rectangle {
        id: secret
        property string hint: "Password, then Enter"
        property bool wrong: false
        property alias input: password
        signal entered(string text)
        signal gaveUp
        Layout.fillWidth: true
        implicitHeight: 28
        radius: Math.min(Theme.radius, 8)
        color: "transparent"
        border { width: 1; color: secret.wrong ? Theme.alert : Theme.accent }
        TextInput {
            id: password
            anchors { fill: parent; leftMargin: 8; rightMargin: 8 }
            verticalAlignment: TextInput.AlignVCenter
            echoMode: TextInput.Password
            clip: true
            color: Theme.foreground
            font { family: Theme.font; pixelSize: 13 }
            onAccepted: { const typed = text; text = ""; secret.entered(typed); }
            Keys.onEscapePressed: { text = ""; secret.gaveUp(); }
            Label { visible: !password.text; anchors.verticalCenter: parent.verticalCenter; text: secret.hint; color: secret.wrong ? Theme.alert : Theme.muted; font.bold: false }
        }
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
            Switch {
                visible: System.vpns.length > 0
                Layout.columnSpan: 2
                name: "VPN"
                detail: System.switching ? "…" : System.vpns.filter(vpn => vpn.active).map(vpn => vpn.name).join(", ") || "Off"
                on: !!sidebar.vpn
                unfolds: "vpn"
                // The one that is on goes off; the only one goes on; else somebody has to choose.
                onToggled: {
                    if (sidebar.vpn) System.setVpn(sidebar.vpn, false);
                    else if (System.vpns.length === 1) System.setVpn(System.vpns[0], true);
                    else sidebar.list = "vpn";
                }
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
            Small { visible: Osk.program !== ""; text: "KEYS"; on: Osk.shown; onClicked: Osk.toggle() }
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
                        readonly property bool simple: open || [WifiSecurityType.WpaPsk, WifiSecurityType.Wpa2Psk, WifiSecurityType.Sae].includes(modelData.security)
                        property bool failed: false
                        /// The network was not saved before this attempt.
                        property bool fresh: false
                        Connections {
                            target: network.modelData
                            function onConnectionFailed(reason) {
                                const it = network.modelData;
                                const password = network.simple && !network.open && [ConnectionFailReason.NoSecrets, ConnectionFailReason.WifiAuthTimeout].includes(reason);
                                // A wrong password must not be saved.
                                if (password && network.fresh && it.known) it.forget();
                                network.failed = password;
                                if (password && sidebar.open && sidebar.list === "wifi") { Panels.pinned = true; sidebar.asking = it.name; }
                                else System.tell("Not connected to " + it.name, password ? "Wrong password?" : "The network did not answer");
                            }
                            function onConnectedChanged() { if (network.modelData.connected) network.failed = false; }
                        }
                        Layout.fillWidth: true
                        spacing: 4
                        Entry {
                            name: network.modelData.name
                            active: network.modelData.connected
                            detail: network.modelData.stateChanging ? "…" : (network.modelData.connected ? "connected  " : network.modelData.known ? "saved  " : network.open ? "open  " : "") + Math.round(network.modelData.signalStrength * 100) + "%"
                            saved: network.modelData.known
                            onForgotten: network.modelData.forget()
                            onChosen: {
                                const it = network.modelData;
                                if (it.connected) it.disconnect();
                                else if (it.known || network.open) it.connect();
                                else if (!network.simple) System.tell(it.name, "This kind of network is set up with nm-connection-editor or nmcli");
                                else {
                                    // Typing needs the keyboard, and the panel must not close.
                                    Panels.pinned = true;
                                    sidebar.asking = sidebar.asking === it.name ? "" : it.name;
                                }
                            }
                        }
                        Secret {
                            visible: sidebar.asking === network.modelData.name
                            onVisibleChanged: if (visible) input.forceActiveFocus()
                            wrong: network.failed
                            hint: wrong ? "Wrong password? Once more, then Enter" : "Password, then Enter"
                            onEntered: text => {
                                if (!text) return;
                                network.fresh = !network.modelData.known;
                                network.failed = false;
                                network.modelData.connectWithPsk(text);
                                sidebar.asking = "";
                            }
                            onGaveUp: sidebar.asking = ""
                        }
                    }
                }
                Box {
                    visible: Networking.wifiEnabled
                    Layout.fillWidth: true
                    flat: true
                    tint: Theme.accentDim
                    text: System.joining ? "CONNECTING…" : hidden.open ? "- HIDDEN NETWORK" : "+ HIDDEN NETWORK"
                    onClicked: {
                        if (System.joining) return;
                        hidden.open = !hidden.open;
                        // Typing needs the keyboard, and the panel must not close.
                        if (hidden.open) { Panels.pinned = true; hiddenName.input.forceActiveFocus(); }
                    }
                }
                Fold {
                    id: hidden
                    spacing: 2
                    Secret { id: hiddenName; input.echoMode: TextInput.Normal; hint: "Name, then Enter"; onEntered: text => { input.text = text; if (text) hiddenPassword.input.forceActiveFocus(); } onGaveUp: hidden.open = false }
                    Secret {
                        id: hiddenPassword
                        hint: "Password, or only Enter for an open one"
                        onEntered: text => {
                            const name = hiddenName.input.text;
                            if (!name) { hiddenName.input.forceActiveFocus(); return; }
                            System.joinHidden(name, text);
                            hiddenName.input.text = "";
                            hidden.open = false;
                        }
                        onGaveUp: hidden.open = false
                    }
                }
            }
        }
        Fold {
            open: sidebar.list === "vpn" && System.vpns.length > 0
            Card {
                title: "VPN"
                spacing: 2
                Repeater {
                    model: System.vpns
                    Entry {
                        required property var modelData
                        name: modelData.name
                        active: modelData.active
                        detail: System.switching === modelData.id ? "…" : modelData.active ? "connected" : ""
                        onChosen: System.setVpn(modelData, !modelData.active)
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
                        saved: modelData.paired
                        onForgotten: modelData.forget()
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
            visible: !!System.output || !!System.input || System.brightness >= 0 || Displays.list.length > 0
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
            Repeater {
                // By number: a new list must not take the slider out of the hand.
                model: Displays.list.length
                ColumnLayout {
                    required property int index
                    readonly property var display: Displays.list[index]
                    spacing: 2
                    Label { text: parent.display?.name ?? ""; color: Theme.muted; font { pixelSize: 11; bold: false } }
                    Meter { name: "BRI"; interactive: true; value: parent.display?.value ?? 0; onMoved: value => Displays.setBrightness(parent.display, value) }
                }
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
