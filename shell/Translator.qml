// Translates a few words: `trans` (translate-shell), or the model of the chat.
pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

Singleton {
    id: translator
    readonly property bool shell: Tools.has("trans")
    readonly property bool possible: shell || Chat.url !== ""
    /// "uk"; without a setting the language of the system.
    readonly property string language: {
        const set = Theme.settings["shell.translate_to"] || Qt.locale().name.split("_")[0];
        return /^[a-zA-Z-]{2,8}$/.test(set) && set !== "C" ? set : "en";
    }
    /// What was asked, and what came of it.
    property string source: ""
    property string answer: ""
    property string problem: ""
    readonly property bool busy: worker.running

    function ask(text) {
        if (!possible || !text) return;
        source = text;
        answer = problem = "";
        // The one before must be gone first: its answer would count for this.
        if (worker.running) { worker.again = true; worker.signal(15); return; }
        worker.modelled = !shell;
        if (shell) {
            worker.input = text;
            worker.command = ["timeout", "20", "trans", "-b", "-no-ansi", ":" + language];
        } else {
            const name = Qt.locale(language).nativeLanguageName || language;
            worker.input = Chat.curl({ stream: false, messages: [
                { role: "system", content: "Translate what the user writes into " + name + " (" + language + "). Answer with the translation only." },
                { role: "user", content: text }] });
            worker.command = ["curl", "-sS", "--proto", "=http,https", "--connect-timeout", "10", "--max-time", "60", "-K", "-"];
        }
        worker.stdinEnabled = true;
        worker.running = true;
    }
    Process {
        id: worker
        property string input: ""
        property bool modelled: false
        property bool again: false
        onStarted: { write(input); input = ""; stdinEnabled = false; }
        stdout: StdioCollector { id: said }
        stderr: StdioCollector { id: complaint }
        onExited: code => {
            if (again) { again = false; Qt.callLater(translator.ask, translator.source); return; }
            let text = said.text.trim();
            if (modelled && text) {
                try {
                    const reply = JSON.parse(text);
                    if (reply.error) translator.problem = String(reply.error.message ?? reply.error).slice(0, 200);
                    text = reply.choices?.[0]?.message?.content?.trim() ?? "";
                } catch (error) { text = ""; }
            }
            translator.answer = text;
            if (!text && !translator.problem) translator.problem = complaint.text.trim().split("\n")[0].replace(/^curl: \(\d+\) /, "") || "No answer";
        }
    }
}
