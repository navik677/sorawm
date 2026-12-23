// A conversation with a language model that speaks the protocol of OpenAI: a server
// on this computer, or OpenRouter. `[shell]`: chat_url, chat_model, chat_key_file.
// Nothing is written to disk.
pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

Singleton {
    id: chat

    readonly property string router: "https://openrouter.ai/api/v1"
    /// The address above `/chat/completions`. Without one: OpenRouter if there is a
    /// key for it, else the model server that the AI card watches.
    readonly property string url: {
        const set = (Theme.settings["shell.chat_url"] ?? "").replace(/\/+$/, "");
        if (set) return set;
        if (Ai.keyFile) return router;
        const local = Ai.url.match(/^https?:\/\/[^\/]+/);
        return local ? local[0] + "/v1" : "";
    }
    readonly property bool routed: url === router
    readonly property string model: Theme.settings["shell.chat_model"] || (routed ? "openrouter/auto" : "")
    readonly property string keyFile: (Theme.settings["shell.chat_key_file"] ?? "").replace(/^~(?=\/)/, Quickshell.env("HOME"))
    property string ownKey: ""
    // The key of OpenRouter goes to OpenRouter only.
    readonly property string key: keyFile ? ownKey : routed ? Ai.key : ""
    FileView {
        path: chat.keyFile
        printErrors: false
        onLoaded: chat.ownKey = text().trim()
        onLoadFailed: chat.ownKey = ""
    }

    /// { mine, text }
    readonly property ListModel messages: ListModel {}
    readonly property bool busy: request.running
    property string problem: ""

    /// Markdown as `Text.StyledText`: headings, emphasis, code, lists and links.
    /// Everything else stays text, so an answer can neither load pictures nor hide.
    function styled(text) {
        const plain = text => text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
        const link = (text, url) => '<a href="' + url.replace(/"/g, "%22") + '">' + text + "</a>";
        const inline = line => line.split(/(`[^`]+`)/).map((part, i) => {
            if (i % 2) return '<font color="' + Theme.accentDim + '">' + plain(part.slice(1, -1)) + "</font>";
            // Links are put aside, or a _ in one would be emphasis.
            const links = [];
            const aside = (text, url) => { links.push(link(text, url)); return "\u0001" + (links.length - 1) + "\u0001"; };
            return plain(part.replace(/\u0001/g, ""))
                .replace(/!?\[([^\]]+)\]\((https?:\/\/[^\s)]+)[^)]*\)/g, (all, text, url) => aside(text, url))
                .replace(/https?:\/\/[^\s)&]+(?:&amp;[^\s)&]+)*/g, url => aside(url, url))
                .replace(/\*\*(.+?)\*\*/g, "<b>$1</b>")
                .replace(/(^|[\s(])[*_]([^\s*_](?:[^*_]*[^\s*_])?)[*_](?=$|[\s.,;:!?)])/g, "$1<i>$2</i>")
                .replace(/\u0001(\d+)\u0001/g, (all, index) => links[index]);
        }).join("");
        return text.split("\n").map(line => {
            const heading = line.match(/^#{1,6}\s+(.*?)\s*#*$/);
            if (heading) return '<font size="4"><b>' + inline(heading[1]) + "</b></font>";
            const item = line.match(/^(\s*)([-*+]|\d+[.)])\s+(.*)$/);
            if (item) return "&nbsp;".repeat(item[1].length + 1) + (/\d/.test(item[2]) ? item[2] : "•") + "&nbsp;" + inline(item[3]);
            // Columns only stand in a row with all their spaces.
            if (/^\s*\|/.test(line)) return plain(line).replace(/ /g, "&nbsp;");
            if (/^\s*([-*_]\s*){3,}$/.test(line)) return "────────";
            return inline(line.replace(/^>\s?/, "│ "));
        }).join("<br>");
    }

    /// Splits an answer: [words, code, words, ...]. Code that is not closed yet counts.
    function parts(text) {
        const found = [""];
        for (const line of text.split("\n")) {
            const code = found.length % 2 === 0;
            if (/^\s*```/.test(line) && (!code || /^\s*```\s*$/.test(line))) found.push("");
            else found[found.length - 1] += (found[found.length - 1] ? "\n" : "") + line;
        }
        return found;
    }

    function send(text) {
        if (busy || !text.trim() || !url) return false;
        problem = "";
        messages.append({ mine: true, text: text.trim() });
        ask();
        return true;
    }
    /// Once more, after an error.
    function again() { if (!busy && messages.count) { problem = ""; ask(); } }
    function ask() {
        const said = [];
        // The beginning of a very long conversation is left out.
        for (let i = Math.max(0, messages.count - 60); i < messages.count; i++) {
            const message = messages.get(i);
            said.push({ role: message.mine ? "user" : "assistant", content: message.text });
        }
        const body = { stream: true, messages: said };
        request.input = curl(body);
        request.fresh = "";
        request.other = "";
        request.answering = false;
        request.stopped = false;
        request.stdinEnabled = true;
        request.running = true;
    }
    /// What `curl -K -` reads to send this to the server.
    function curl(body) {
        if (model) body.model = model;
        const quoted = text => '"' + text.replace(/[\r\n]/g, "").replace(/\\/g, "\\\\").replace(/"/g, '\\"') + '"';
        return [
            "url = " + quoted(url + "/chat/completions"),
            'header = "Content-Type: application/json"',
            key ? "header = " + quoted("Authorization: Bearer " + key) : "",
            "data-binary = " + quoted(JSON.stringify(body))
        ].join("\n") + "\n";
    }
    function stop() { request.stopped = true; request.signal(15); }
    function clear() { if (busy) stop(); messages.clear(); problem = ""; }

    // Many small parts a second: the text grows at most every 50 ms.
    Timer { id: flush; interval: 50; onTriggered: request.show() }
    Process {
        id: request
        property string input: ""
        property string fresh: ""
        /// Lines that are no part of an answer: errors.
        property string other: ""
        property bool answering: false
        property bool stopped: false
        function show() {
            if (!fresh || stopped && !answering && !chat.messages.count) return;
            if (!answering) { chat.messages.append({ mine: false, text: "" }); answering = true; }
            const last = chat.messages.count - 1;
            chat.messages.setProperty(last, "text", chat.messages.get(last).text + fresh);
            fresh = "";
        }
        function read(raw) {
            // The empty line between two events may still be there.
            const line = raw.trim();
            if (!line.startsWith("data:")) {
                // `:` is a sign of life, `event:` and the like say nothing here.
                if (line && !/^(:|event:|id:|retry:)/.test(line)) other += line + "\n";
                return;
            }
            const data = line.slice(5).trim();
            if (!data || data === "[DONE]") return;
            try {
                const part = JSON.parse(data);
                if (part.error) other = data;
                const text = part.choices?.[0]?.delta?.content;
                if (typeof text === "string" && text) { fresh += text; if (!flush.running) flush.start(); }
            } catch (error) { other += data + "\n"; }
        }
        // The key and the words go through stdin: everybody can read arguments.
        command: ["curl", "-sS", "-N", "--proto", "=http,https", "--connect-timeout", "10", "--max-time", "900", "-K", "-"]
        onStarted: { write(input); input = ""; stdinEnabled = false; }
        stdout: SplitParser { onRead: line => request.read(line) }
        stderr: StdioCollector { id: curlError }
        onExited: code => {
            flush.stop();
            show();
            if (stopped) return;
            let said = other.trim();
            try { const error = [].concat(JSON.parse(said))[0].error; said = error?.message ?? error; } catch (error) { /* Then as it is. */ }
            if (code) chat.problem = curlError.text.trim().replace(/^curl: \(\d+\) /, "") || "No answer";
            else if (said || !answering) chat.problem = String(said || "An empty answer").slice(0, 300);
        }
    }
}
