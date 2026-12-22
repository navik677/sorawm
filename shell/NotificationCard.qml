import Quickshell
import Quickshell.Services.Notifications
import Quickshell.Widgets
import QtQuick
import QtQuick.Layouts

Rectangle {
    id: card
    /// A `Notification`, or a plain object from an earlier run.
    required property var notification
    /// Others of the same program that are not shown; -1: they are shown below.
    property int more: 0
    signal unfold
    signal clearGroup
    readonly property bool critical: notification?.urgency === NotificationUrgency.Critical
    signal dismissed

    implicitHeight: column.implicitHeight + 20
    radius: Theme.radius
    color: Theme.panel
    border { width: 1; color: critical ? Theme.alert : Theme.outline }

    // Keeps the text while the card of a closed notification slides out.
    RetainableLock { object: card.notification?.past ? null : card.notification; locked: true }

    // A click does what the program offers for it and removes the card.
    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
        onClicked: mouse => {
            const action = card.notification.actions.find(action => action.identifier === "default");
            if (mouse.button === Qt.LeftButton && action) action.invoke();
            card.dismissed();
        }
    }
    ColumnLayout {
        id: column
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: 10 }
        spacing: 6
        RowLayout {
            spacing: 10
            Layout.fillWidth: true
            ClippingRectangle {
                visible: picture.status === Image.Ready
                Layout.alignment: Qt.AlignTop
                implicitWidth: 40
                implicitHeight: 40
                radius: Math.min(Theme.radius, 8)
                color: "transparent"
                Image {
                    id: picture
                    readonly property var n: card.notification
                    anchors.fill: parent
                    asynchronous: true
                    sourceSize: Qt.size(80, 80)
                    fillMode: Image.PreserveAspectCrop
                    source: n ? (n.image ?? "") || (n.appIcon ? Quickshell.iconPath(n.appIcon, true) : "") : ""
                }
            }
            ColumnLayout {
                spacing: 2
                Layout.fillWidth: true
                RowLayout {
                    Layout.fillWidth: true
                    Label { Layout.fillWidth: true; text: card.notification?.appName ?? ""; color: Theme.muted; font.pixelSize: 11 }
                    Label { text: Notifications.ago(card.notification, clock.date.getTime()); color: Theme.muted; font { pixelSize: 11; bold: false } }
                    SystemClock { id: clock; precision: SystemClock.Minutes; enabled: card.visible }
                }
                Label { Layout.fillWidth: true; text: card.notification?.summary ?? ""; color: card.critical ? Theme.alert : Theme.accent }
                Label {
                    Layout.fillWidth: true
                    visible: text !== ""
                    // Some programs send markup although none was offered.
                    text: (card.notification?.body ?? "").replace(/<[^>]*>/g, "")
                    wrapMode: Text.Wrap
                    maximumLineCount: 5
                    font { pixelSize: 12; bold: false }
                }
            }
        }
        Flow {
            id: actions
            readonly property var list: (card.notification?.actions ?? []).filter(action => action.identifier !== "default")
            Layout.fillWidth: true
            visible: list.length > 0
            spacing: 6
            Repeater {
                model: actions.list
                Box {
                    required property NotificationAction modelData
                    maximumWidth: 200
                    text: modelData.text
                    onClicked: { modelData.invoke(); card.dismissed(); }
                }
            }
        }
        RowLayout {
            Layout.fillWidth: true
            visible: card.more !== 0
            spacing: 6
            Box { text: card.more > 0 ? "+ " + card.more + " MORE" : "- LESS"; tint: Theme.accentDim; onClicked: card.unfold() }
            Box { text: "CLEAR"; tint: Theme.accentDim; onClicked: card.clearGroup() }
        }
    }
}
