// The question for a password, above everything else but the lock screen.
import Quickshell
import Quickshell.Wayland
import Quickshell.Widgets
import QtQuick
import QtQuick.Layouts

PanelWindow {
    id: dialog
    /// An AuthFlow of polkit, or null.
    property var flow: null
    readonly property bool open: !!flow && !flow.isCompleted
    /// Kept while the dialog fades out.
    property string message: ""
    property string action: ""
    property string problem: ""
    /// The answer is being checked.
    readonly property bool busy: open && !flow.isResponseRequired

    onOpenChanged: {
        password.text = "";
        problem = "";
        if (!open) return;
        Panels.close();
        message = flow.message;
        action = flow.actionId;
        password.forceActiveFocus();
    }
    Connections {
        target: dialog.flow
        // polkit asks again after a wrong password.
        function onAuthenticationFailed() { dialog.problem = "That was not right"; password.text = ""; shake.restart(); }
        function onSupplementaryMessageChanged() { if (dialog.flow.supplementaryMessage) dialog.problem = dialog.flow.supplementaryMessage; }
        function onIsResponseRequiredChanged() { if (dialog.flow?.isResponseRequired) password.forceActiveFocus(); }
    }

    function accept() {
        if (!open || !flow.isResponseRequired) return;
        problem = "";
        flow.submit(password.text);
        password.text = "";
    }
    function cancel() { if (open) flow.cancelAuthenticationRequest(); }

    anchors { top: true; bottom: true; left: true; right: true }
    exclusionMode: ExclusionMode.Ignore
    color: "transparent"
    visible: open || shown.value > 0
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "sora-shell-auth"
    WlrLayershell.keyboardFocus: open ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None

    Spring { id: shown; target: dialog.open ? 1 : 0; settle: dialog.open ? Motion.enter : Motion.leave }
    Rectangle {
        anchors.fill: parent
        color: "#000000"
        opacity: 0.5 * shown.value
        // Neither a click beside it nor one through it: only a button answers.
        MouseArea { anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.AllButtons }
    }
    Rectangle {
        id: box
        width: Math.min(440, parent.width - 32)
        height: column.implicitHeight + 40
        x: Math.round((parent.width - width) / 2) + shake.offset
        y: Math.round((parent.height - height) / 2 + 40 * (1 - shown.value))
        opacity: Math.min(1, shown.value)
        radius: Theme.radius
        color: Theme.panel
        border { width: Theme.border; color: dialog.problem ? Theme.alert : Theme.accent }
        Behavior on border.color { Tint {} }

        SequentialAnimation {
            id: shake
            property real offset: 0
            loops: 2
            NumberAnimation { target: shake; property: "offset"; to: -8; duration: 40 }
            NumberAnimation { target: shake; property: "offset"; to: 8; duration: 80 }
            NumberAnimation { target: shake; property: "offset"; to: 0; duration: 40 }
        }
        ColumnLayout {
            id: column
            anchors { left: parent.left; right: parent.right; top: parent.top; margins: 20 }
            spacing: 12
            Label { text: "PASSWORD NEEDED"; color: Theme.accent; font.pixelSize: 15 }
            Label { Layout.fillWidth: true; text: dialog.message; wrapMode: Text.Wrap; maximumLineCount: 6 }
            Label { Layout.fillWidth: true; text: dialog.action; color: Theme.muted; elide: Text.ElideMiddle; font { pixelSize: 11; bold: false } }
            Flow {
                Layout.fillWidth: true
                visible: (dialog.flow?.identities.length ?? 0) > 1
                spacing: 6
                Repeater {
                    model: dialog.flow?.identities ?? []
                    Box {
                        required property var modelData
                        text: modelData.displayName || modelData.string
                        on: dialog.flow?.selectedIdentity === modelData
                        onClicked: dialog.flow.selectedIdentity = modelData
                    }
                }
            }
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 34
                radius: Math.min(Theme.radius, 8)
                color: "transparent"
                border { width: 1; color: password.activeFocus ? Theme.accent : Theme.outline }
                TextInput {
                    id: password
                    anchors { fill: parent; leftMargin: 10; rightMargin: 10 }
                    verticalAlignment: TextInput.AlignVCenter
                    readOnly: dialog.busy
                    echoMode: dialog.flow?.responseVisible ? TextInput.Normal : TextInput.Password
                    clip: true
                    color: Theme.foreground
                    selectionColor: Theme.accentDim
                    font { family: Theme.font; pixelSize: 14 }
                    onAccepted: dialog.accept()
                    Keys.onEscapePressed: dialog.cancel()
                    Label {
                        visible: !password.text
                        anchors.verticalCenter: parent.verticalCenter
                        text: dialog.busy ? "Checking…" : (dialog.flow?.inputPrompt ?? "").replace(/:\s*$/, "") || "Password"
                        color: Theme.muted
                        font.bold: false
                    }
                }
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Label { Layout.fillWidth: true; text: dialog.problem; color: Theme.alert; font.pixelSize: 12 }
                Box { implicitHeight: 28; text: "CANCEL"; tint: Theme.accentDim; onClicked: dialog.cancel() }
                Box { implicitHeight: 28; implicitWidth: 72; text: "OK"; on: true; onClicked: dialog.accept() }
            }
        }
    }
}
