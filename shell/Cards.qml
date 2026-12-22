// A list of notifications: cards slide in and out at the side, the others move over.
import QtQuick

ListView {
    id: cards
    spacing: 8
    property bool fromLeft: false
    readonly property int away: fromLeft ? -60 : 60
    boundsBehavior: Flickable.StopAtBounds

    component Slide: NumberAnimation { duration: Motion.enter; easing.type: Easing.OutQuint }
    add: Transition {
        Slide { property: "x"; from: cards.away; to: 0 }
        Slide { property: "opacity"; from: 0; to: 1 }
    }
    remove: Transition {
        NumberAnimation { property: "x"; to: cards.away; duration: Motion.leave; easing.type: Easing.InOutCubic }
        NumberAnimation { property: "opacity"; to: 0; duration: Motion.leave; easing.type: Easing.InOutCubic }
    }
    // Also finishes what `add` began: a second card interrupts the first one.
    displaced: Transition {
        Slide { property: "y" }
        Slide { property: "x"; to: 0 }
        Slide { property: "opacity"; to: 1 }
    }
}
