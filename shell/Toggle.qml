// ON / OFF for a setting.
import QtQuick

Choice {
    required property string key
    property bool fallback: true
    options: [{ text: "ON", value: true }, { text: "OFF", value: false }]
    value: Config.value(key, fallback) === true
    onChosen: value => Config.set(key, value)
}
