import QtQuick

Text {
    color: Theme.foreground
    elide: Text.ElideRight
    // Titles come from other programs.
    textFormat: Text.PlainText
    font { family: Theme.font; pixelSize: 13; bold: true; features: ({ "zero": 1 }) }
}
