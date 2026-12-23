// Timer, to-do list and notes of `Desk`, in a panel at the left.
import QtQuick
import QtQuick.Layouts

Drawer {
    id: panel
    name: "desk"
    edge: "left"
    panelWidth: 380
    onOpenChanged: if (open) { notes.text = Desk.notes; entry.forceActiveFocus(); } else Desk.write(notes.text)
    onPinnedChanged: if (pinned) entry.forceActiveFocus()

    component Line: TextInput {
        verticalAlignment: TextInput.AlignVCenter
        clip: true
        selectByMouse: true
        color: Theme.foreground
        selectionColor: Theme.accentDim
        font { family: Theme.font; pixelSize: 13 }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 10

        Card {
            title: "TIMER"
            RowLayout {
                visible: Desk.end > 0
                Layout.fillWidth: true
                spacing: 6
                Label { Layout.fillWidth: true; text: Desk.clock(Desk.left); color: Theme.accent; font.pixelSize: 28 }
                Box { text: "+5 MIN"; onClicked: Desk.longer(5) }
                Box { text: "STOP"; tint: Theme.alert; onClicked: Desk.stop() }
            }
            Rectangle {
                id: track
                visible: Desk.end > 0
                Layout.fillWidth: true
                implicitHeight: 6
                radius: Math.min(Theme.radius, 3)
                color: Theme.surface
                Rectangle {
                    width: parent.width * (Desk.length > 0 ? Math.min(1, Desk.left * 1000 / Desk.length) : 0)
                    height: parent.height
                    radius: parent.radius
                    color: Theme.accent
                    Behavior on width { enabled: panel.open; NumberAnimation { duration: Motion.leave; easing.type: Easing.OutCubic } }
                }
            }
            RowLayout {
                visible: !Desk.end
                Layout.fillWidth: true
                spacing: 6
                Repeater {
                    model: [5, 10, 25, 50]
                    Box { required property int modelData; Layout.fillWidth: true; implicitHeight: 28; text: modelData + " MIN"; onClicked: Desk.start(modelData) }
                }
            }
        }

        Card {
            title: Desk.open ? "TO DO  " + Desk.open : "TO DO"
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 28
                radius: Math.min(Theme.radius, 8)
                color: "transparent"
                border { width: 1; color: entry.activeFocus ? Theme.accent : Theme.outline }
                Line {
                    id: entry
                    anchors { fill: parent; leftMargin: 8; rightMargin: 8 }
                    focus: true
                    onAccepted: { Desk.add(text); clear(); list.positionViewAtEnd(); }
                    KeyNavigation.tab: notes
                    Label { visible: !entry.text; anchors.verticalCenter: parent.verticalCenter; text: "Something to do, Enter"; color: Theme.muted; font.bold: false }
                }
            }
            ListView {
                id: list
                visible: count > 0
                Layout.fillWidth: true
                implicitHeight: Math.min(contentHeight, panel.height * 0.4)
                clip: true
                spacing: 2
                boundsBehavior: Flickable.StopAtBounds
                model: Desk.tasks
                delegate: Rectangle {
                    id: task
                    required property var modelData
                    required property int index
                    width: ListView.view.width
                    height: Math.max(26, words.implicitHeight + 10)
                    radius: Math.min(Theme.radius, 6)
                    color: over.hovered ? Theme.surface : "transparent"
                    HoverHandler { id: over }
                    TapHandler { onTapped: Desk.toggle(task.index) }
                    Rectangle {
                        id: mark
                        x: 6; y: 7
                        width: 12; height: 12
                        radius: Math.min(Theme.radius, 3)
                        color: task.modelData.done ? Theme.accentDim : "transparent"
                        border { width: 1; color: task.modelData.done ? Theme.accentDim : Theme.accent }
                    }
                    Label {
                        id: words
                        anchors { left: mark.right; leftMargin: 8; right: gone.left; rightMargin: 4; verticalCenter: parent.verticalCenter }
                        text: task.modelData.text
                        wrapMode: Text.Wrap
                        color: task.modelData.done ? Theme.muted : Theme.foreground
                        font { bold: false; strikeout: task.modelData.done }
                    }
                    Box { id: gone; anchors { right: parent.right; rightMargin: 2; verticalCenter: parent.verticalCenter } opacity: over.hovered ? 1 : 0; flat: true; implicitWidth: 22; padding: 1; text: "×"; tint: Theme.alert; onClicked: Desk.remove(task.index) }
                }
            }
            Box { visible: Desk.tasks.length > Desk.open; text: "CLEAR DONE"; tint: Theme.accentDim; onClicked: Desk.clearDone() }
        }

        Card {
            id: paper
            Layout.fillHeight: true
            title: "NOTES"
            Flickable {
                id: page
                Layout.fillWidth: true
                implicitHeight: paper.height - 48
                clip: true
                contentHeight: Math.max(height, notes.implicitHeight)
                boundsBehavior: Flickable.StopAtBounds
                TextEdit {
                    id: notes
                    width: page.width
                    height: page.contentHeight
                    wrapMode: TextEdit.Wrap
                    textFormat: TextEdit.PlainText
                    selectByMouse: true
                    color: Theme.foreground
                    selectionColor: Theme.accentDim
                    font { family: Theme.font; pixelSize: 13 }
                    onTextChanged: if (activeFocus) keep.restart()
                    onCursorRectangleChanged: {
                        if (cursorRectangle.y < page.contentY) page.contentY = cursorRectangle.y;
                        else if (cursorRectangle.y + cursorRectangle.height > page.contentY + page.height) page.contentY = cursorRectangle.y + cursorRectangle.height - page.height;
                    }
                    Timer { id: keep; interval: 1000; onTriggered: Desk.write(notes.text) }
                    Label { visible: !notes.text; text: "Saved as you write"; color: Theme.muted; font.bold: false }
                }
            }
        }
    }
}
