// Settings: panels, weather, AI.
import QtQuick
import QtQuick.Layouts

ColumnLayout {
    spacing: 12
    Card {
        title: "SHELL"
        Setting { name: "Hidden panels"; detail: "Open at the edges of the screen"; keys: ["shell.edges"]; Toggle { key: "shell.edges" } }
        Setting { name: "Lyrics"; detail: "Asks lrclib.net for the song"; keys: ["shell.lyrics"]; Toggle { key: "shell.lyrics"; fallback: false } }
        Setting { name: "Keep notifications"; detail: "Over a restart, for a week"; keys: ["shell.notification_history"]; Toggle { key: "shell.notification_history" } }
        Setting { name: "Web search"; detail: "%s: what was typed. Empty: none"; keys: ["shell.search"]; Field { value: Config.value("shell.search", "https://duckduckgo.com/?q=%s"); pattern: /^(https?:\/\/\S*%s\S*)?$/; onAccepted: text => Config.set("shell.search", text) } }
        Setting { name: "City"; detail: "For the weather"; keys: ["shell.city"]; Field { value: Config.value("shell.city", ""); hint: "None: no weather"; onAccepted: text => Config.set("shell.city", text) } }
        Setting { name: "Calendars"; detail: "ics files, folders or addresses, with commas between"; keys: ["shell.calendars"]; Field { value: Config.value("shell.calendars", ""); hint: "~/.calendars, https://…"; onAccepted: text => Config.set("shell.calendars", text) } }
        Setting { name: "Translate to"; detail: "alt+space, then @"; keys: ["shell.translate_to"]; Field { value: Config.value("shell.translate_to", ""); hint: Translator.language; onAccepted: text => Config.set("shell.translate_to", text) } }
    }
    Card {
        title: "SCREENSHOTS"
        Setting { name: "Folder"; keys: ["shell.screenshots"]; Field { value: Config.value("shell.screenshots", ""); hint: "~/Pictures/Screenshots"; onAccepted: text => Config.set("shell.screenshots", text) } }
        Setting {
            name: "Sound of recordings"
            keys: ["shell.record_sound"]
            Choice { options: [{ text: "NONE", value: "none" }, { text: "SYSTEM", value: "system" }, { text: "MIC", value: "microphone" }]; value: Config.value("shell.record_sound", "none"); onChosen: value => Config.set("shell.record_sound", value) }
        }
    }
    Card {
        title: "AI"
        Setting { name: "Local model"; detail: "Address that answers while it runs"; keys: ["shell.ai_url"]; Field { value: Config.value("shell.ai_url", ""); hint: "http://127.0.0.1:8080/health"; pattern: /^(https?:\/\/\S+)?$/; onAccepted: text => Config.set("shell.ai_url", text) } }
        Setting { name: "Its name"; keys: ["shell.ai_name"]; Field { value: Config.value("shell.ai_name", ""); hint: "As the server says"; onAccepted: text => Config.set("shell.ai_name", text) } }
        Setting { name: "Chat server"; detail: "OpenAI's protocol. Empty: OpenRouter with a key, else the local model"; keys: ["shell.chat_url"]; Field { value: Config.value("shell.chat_url", ""); hint: Chat.url || "http://127.0.0.1:11434/v1"; pattern: /^(https?:\/\/\S+)?$/; onAccepted: text => Config.set("shell.chat_url", text) } }
        Setting { name: "Chat model"; keys: ["shell.chat_model"]; Field { value: Config.value("shell.chat_model", ""); hint: Chat.model || "What the server has"; onAccepted: text => Config.set("shell.chat_model", text) } }
        Setting { name: "Key file"; detail: "Only the path is kept in the settings"; keys: ["shell.chat_key_file"]; Field { value: Config.value("shell.chat_key_file", ""); hint: "None: the one for OpenRouter"; onAccepted: text => Config.set("shell.chat_key_file", text) } }
        Setting {
            name: "Ask the local model"
            keys: ["shell.ai_interval"]
            Choice { options: [5, 15, 60, 300].map(seconds => ({ text: seconds < 60 ? seconds + " S" : seconds / 60 + " MIN", value: seconds })); value: Config.value("shell.ai_interval", 15); onChosen: value => Config.set("shell.ai_interval", value) }
        }
        Setting {
            name: "Count tokens and limits"
            keys: ["shell.ai_limits_interval"]
            Choice { options: [1, 5, 15, 60].map(minutes => ({ text: minutes + " MIN", value: minutes * 60 })); value: Config.value("shell.ai_limits_interval", 300); onChosen: value => Config.set("shell.ai_limits_interval", value) }
        }
    }
}
