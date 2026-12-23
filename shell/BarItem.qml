// One thing in the bar: a word or a symbol, and a value.
import QtQuick

Box {
    property string word: ""
    property string icon: ""
    property string value: ""
    /// Hidden while there is nothing to tell.
    property bool shown: true

    flat: Look.style !== "boxes"
    bare: Look.style === "plain"
    padding: Look.vertical ? 2 : 6
    implicitWidth: Look.vertical ? Look.size - 6 : Math.min(maximumWidth, label.implicitWidth + 14)
    implicitHeight: Look.vertical ? label.implicitHeight + 8 : Look.size - 6
    label.font.pixelSize: Look.fontSize
    text: {
        const first = Look.labels === "icons" && icon ? icon : Look.labels === "values" && value ? "" : word;
        return [first, value].filter(part => part).join(Look.vertical ? "\n" : " ");
    }
}
