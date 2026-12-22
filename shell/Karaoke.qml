// The lyrics around the line being sung.
import QtQuick

Item {
    id: karaoke
    implicitHeight: 132
    clip: true

    ListView {
        id: list
        anchors.fill: parent
        model: Lyrics.lines
        // The current line stays in the middle.
        preferredHighlightBegin: height / 2 - 14
        preferredHighlightEnd: height / 2 + 14
        highlightRangeMode: hover.hovered ? ListView.NoHighlightRange : ListView.ApplyRange
        highlightFollowsCurrentItem: !hover.hovered
        highlightMoveDuration: Motion.enter
        highlightMoveVelocity: -1
        boundsBehavior: Flickable.StopAtBounds
        delegate: Item {
            id: line
            required property var modelData
            required property int index
            readonly property int distance: Math.abs(index - Lyrics.current)
            width: ListView.view.width
            height: 26
            Label {
                anchors.centerIn: parent
                width: Math.min(implicitWidth, parent.width - 20)
                text: line.modelData.text || "♪"
                color: line.distance === 0 ? Theme.accent : Theme.foreground
                opacity: line.distance === 0 ? 1 : area.containsMouse ? 0.9 : Math.max(0.2, 0.65 - line.distance * 0.15)
                scale: line.distance === 0 ? 1.15 : 1
                Behavior on color { Tint {} }
                Behavior on opacity { NumberAnimation { duration: Motion.leave; easing.type: Easing.OutCubic } }
                Behavior on scale { NumberAnimation { duration: Motion.leave; easing.type: Easing.OutCubic } }
            }
            MouseArea {
                id: area
                anchors.fill: parent
                hoverEnabled: true
                enabled: Media.player?.canSeek ?? false
                onClicked: { Media.player.position = line.modelData.time; Lyrics.follow(); }
            }
        }
    }
    // Not a plain binding: the list sets the index itself with every new model.
    Binding { target: list; property: "currentIndex"; value: Lyrics.current }
    // Holds still for somebody who wants to read or click.
    HoverHandler { id: hover }
}
