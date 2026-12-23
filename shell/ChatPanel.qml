// The conversation of `Chat`, in a panel at the left.
import Quickshell
import QtQuick
import QtQuick.Layouts

Drawer {
    id: panel
    name: "chat"
    edge: "left"
    panelWidth: 480
    onOpenChanged: if (open) input.forceActiveFocus()
    onPinnedChanged: if (pinned) input.forceActiveFocus()

    component Copy: Box {
        property string what
        text: done.running ? "COPIED" : "COPY"
        onClicked: { Quickshell.clipboardText = what; done.restart(); }
        Timer { id: done; interval: 1200 }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 10

        RowLayout {
            Layout.fillWidth: true
            spacing: 6
            Label { text: "CHAT"; color: Theme.muted }
            Label { Layout.fillWidth: true; text: Chat.model || (Chat.url ? Ai.name : ""); font.bold: false; color: Theme.muted }
            Box { visible: Chat.messages.count > 0; text: "NEW"; onClicked: { Chat.clear(); input.forceActiveFocus(); } }
        }

        ListView {
            id: list
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: 10
            model: Chat.messages
            boundsBehavior: Flickable.StopAtBounds
            /// Follows the answer until one scrolls up.
            property bool follow: true
            onMovementEnded: follow = atYEnd
            onContentHeightChanged: if (follow) positionViewAtEnd()
            onHeightChanged: if (follow) positionViewAtEnd()
            onCountChanged: { follow = true; positionViewAtEnd(); }
            add: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Motion.enter } }

            delegate: Item {
                id: message
                required property bool mine
                required property string text
                required property int index
                readonly property bool writing: Chat.busy && index === list.count - 1
                /// Words and code by turns.
                readonly property var parts: mine ? [text] : Chat.parts(text)
                width: list.width
                height: mine ? bubble.height : answer.height
                HoverHandler { id: over }
                Rectangle {
                    id: bubble
                    visible: message.mine
                    anchors.right: parent.right
                    width: Math.min(parent.width - 40, own.implicitWidth + 20)
                    height: own.implicitHeight + 16
                    radius: Math.min(Theme.radius, 12)
                    color: Theme.surface
                    Label { id: own; anchors { fill: parent; margins: 8; leftMargin: 10; rightMargin: 10 } text: message.mine ? message.text : ""; wrapMode: Text.Wrap; font.bold: false }
                }
                Column {
                    id: answer
                    visible: !message.mine
                    width: parent.width
                    spacing: 8
                    Repeater {
                        // A number: longer text does not make all of it anew.
                        model: message.mine ? 0 : message.parts.length
                        Loader {
                            id: part
                            required property int index
                            readonly property string text: message.parts[index] ?? ""
                            width: answer.width
                            visible: text.trim() !== ""
                            sourceComponent: index % 2 ? code : words
                            Component {
                                id: words
                                Text {
                                    text: Chat.styled(part.text.trim())
                                    textFormat: Text.StyledText
                                    wrapMode: Text.Wrap
                                    lineHeight: 1.15
                                    color: Theme.foreground
                                    linkColor: Theme.accent
                                    font { family: Theme.font; pixelSize: 13 }
                                    onLinkActivated: link => { if (/^https?:\/\//.test(link)) Quickshell.execDetached(["xdg-open", link]); }
                                    HoverHandler { enabled: parent.hoveredLink !== ""; cursorShape: Qt.PointingHandCursor }
                                }
                            }
                            Component {
                                id: code
                                Rectangle {
                                    implicitHeight: lines.implicitHeight + 16
                                    radius: Math.min(Theme.radius, 8)
                                    color: Theme.surface
                                    TextEdit {
                                        id: lines
                                        anchors { fill: parent; margins: 8 }
                                        text: part.text
                                        readOnly: true
                                        selectByMouse: true
                                        wrapMode: TextEdit.WrapAnywhere
                                        textFormat: TextEdit.PlainText
                                        color: Theme.foreground
                                        selectionColor: Theme.accentDim
                                        font { family: Theme.font; pixelSize: 12 }
                                    }
                                    HoverHandler { id: inside }
                                    Copy { anchors { right: parent.right; top: parent.top; margins: 4 } visible: inside.hovered; what: part.text }
                                }
                            }
                        }
                    }
                }
                Copy { anchors { right: parent.right; top: parent.top } visible: !message.mine && over.hovered && !message.writing; what: message.text }
            }
            Label {
                anchors.centerIn: parent
                width: parent.width - 40
                visible: list.count === 0
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                lineHeight: 1.3
                font.bold: false
                color: Theme.muted
                text: Chat.url ? "Ask something.\nWhat you write goes to " + Chat.url.replace(/^https?:\/\/([^\/]+).*/, "$1") + ".\nNothing is kept." : "No model yet.\nSettings > SHELL & AI: the address of a server on this computer, or a key for OpenRouter."
            }
        }

        Box { visible: !Chat.url; Layout.alignment: Qt.AlignHCenter; text: "SETTINGS"; onClicked: { Panels.close(); Panels.settings = true; } }
        // Three dots while the first words are awaited.
        Row {
            visible: Chat.busy
            spacing: 5
            Repeater {
                model: 3
                Rectangle {
                    id: dot
                    required property int index
                    width: 6; height: 6; radius: Math.min(3, Theme.radius)
                    color: Theme.accent
                    SequentialAnimation on opacity {
                        running: Chat.busy && panel.open
                        loops: Animation.Infinite
                        PauseAnimation { duration: dot.index * 140 }
                        NumberAnimation { from: 0.25; to: 1; duration: 280 }
                        NumberAnimation { from: 1; to: 0.25; duration: 280 }
                        PauseAnimation { duration: (2 - dot.index) * 140 }
                    }
                }
            }
        }
        RowLayout {
            visible: Chat.problem !== ""
            Layout.fillWidth: true
            Label { Layout.fillWidth: true; text: Chat.problem; color: Theme.alert; wrapMode: Text.Wrap; maximumLineCount: 4; font.bold: false }
            Box { text: "AGAIN"; onClicked: Chat.again() }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 6
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: Math.min(160, Math.max(34, input.implicitHeight + 16))
                radius: Math.min(Theme.radius, 8)
                color: "transparent"
                border { width: 1; color: input.activeFocus ? Theme.accent : Theme.outline }
                Flickable {
                    id: writing
                    anchors { fill: parent; margins: 8 }
                    clip: true
                    contentHeight: input.implicitHeight
                    boundsBehavior: Flickable.StopAtBounds
                    TextEdit {
                        id: input
                        width: writing.width
                        focus: true
                        enabled: Chat.url !== ""
                        wrapMode: TextEdit.Wrap
                        textFormat: TextEdit.PlainText
                        selectByMouse: true
                        color: Theme.foreground
                        selectionColor: Theme.accentDim
                        font { family: Theme.font; pixelSize: 13 }
                        onCursorRectangleChanged: {
                            if (cursorRectangle.y < writing.contentY) writing.contentY = cursorRectangle.y;
                            else if (cursorRectangle.y + cursorRectangle.height > writing.contentY + writing.height) writing.contentY = cursorRectangle.y + cursorRectangle.height - writing.height;
                        }
                        Keys.onPressed: event => {
                            const enter = event.key === Qt.Key_Return || event.key === Qt.Key_Enter;
                            if (enter && !(event.modifiers & Qt.ShiftModifier)) {
                                if (Chat.send(text)) clear();
                                event.accepted = true;
                            } else if (event.key === Qt.Key_N && event.modifiers & Qt.ControlModifier) {
                                Chat.clear();
                                event.accepted = true;
                            } else if (event.key === Qt.Key_PageUp || event.key === Qt.Key_PageDown) {
                                const way = event.key === Qt.Key_PageUp ? -1 : 1, last = Math.max(0, list.contentHeight - list.height);
                                list.contentY = list.originY + Math.max(0, Math.min(last, list.contentY - list.originY + way * list.height * 0.8));
                                list.follow = list.atYEnd;
                                event.accepted = true;
                            }
                        }
                        Label { visible: !input.text; text: "Enter sends, Shift+Enter: new line"; color: Theme.muted; font.bold: false }
                    }
                }
            }
            Box {
                implicitHeight: 34
                Layout.alignment: Qt.AlignBottom
                text: Chat.busy ? "STOP" : "SEND"
                on: Chat.busy
                onClicked: { if (Chat.busy) Chat.stop(); else if (Chat.send(input.text)) input.clear(); input.forceActiveFocus(); }
            }
        }
    }
}
