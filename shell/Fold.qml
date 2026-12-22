// A part of a column that unfolds, and follows its content when that grows.
import QtQuick
import QtQuick.Layouts

Item {
    id: fold
    property bool open: false
    /// Spacing of the column around it, which has to unfold too.
    property real spacing: 10
    default property alias content: column.data
    readonly property real part: Math.min(1, height / 48)

    Layout.fillWidth: true
    Layout.topMargin: -spacing * (1 - part)
    implicitHeight: size.value
    visible: open || size.value > 0
    clip: true
    opacity: part

    ColumnLayout { id: column; width: parent.width }
    Spring { id: size; target: fold.open ? column.implicitHeight : 0; settle: Motion.leave; precision: 0.3 }
}
