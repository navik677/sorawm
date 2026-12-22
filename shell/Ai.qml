// The local model server, tokens spent today, and the OpenRouter balance.
// `[shell]`: ai_url (answers 2xx while it runs), ai_name, openrouter_key_file, and
// how often to look, in seconds: ai_interval, ai_limits_interval.
pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

Singleton {
    id: ai

    readonly property string url: Theme.settings["shell.ai_url"] ?? ""
    readonly property string name: Theme.settings["shell.ai_name"] || model || "Local model"
    /// As the server names it, when its answer is JSON with `model`.
    property string model: ""
    /// "" until the first answer, then "up" or "down".
    property string status: ""
    property int failures: 0
    readonly property color tint: status === "up" ? Theme.good : Theme.muted

    property var claude: null
    property var opencode: null
    /// { left, today }; left is null for a key without a limit.
    property var openrouter: null
    property string openrouterError: ""
    readonly property string keyFile: (Theme.settings["shell.openrouter_key_file"] ?? "").replace(/^~(?=\/)/, Quickshell.env("HOME"))
    property string key: ""

    function short(count) {
        return count >= 1e6 ? (count / 1e6).toFixed(1) + "M" : count >= 1000 ? Math.round(count / 1000) + "K" : String(count);
    }
    function say(title, body) {
        Quickshell.execDetached(["notify-send", "-a", "AI", "-u", "low", "--", title, body]);
    }

    onUrlChanged: { status = ""; model = ""; failures = 0; }
    function answered(ok) {
        failures = ok ? 0 : failures + 1;
        // One lost request is not an outage.
        if (!ok && failures < 2 && status === "up") return;
        const next = ok ? "up" : "down";
        if (status !== "" && status !== next) say(name + (ok ? " is up" : " is down"), "");
        status = next;
    }
    Process {
        id: ping
        command: ["curl", "-fsS", "--max-time", "5", "--max-filesize", "65536", "--url", ai.url]
        stdout: StdioCollector {
            onStreamFinished: {
                try { ai.model = String(JSON.parse(text).model ?? ai.model); } catch (error) { /* Any answer will do. */ }
            }
        }
        onExited: code => { if (ai.url) ai.answered(code === 0); }
    }
    Timer { interval: 1000 * Math.max(2, Theme.number("shell", "ai_interval", 15)); repeat: true; triggeredOnStart: true; running: ai.url !== ""; onTriggered: ping.running = true }

    function refresh() {
        usage.running = true;
        if (!key) return;
        const request = new XMLHttpRequest();
        request.onreadystatechange = () => {
            if (request.readyState !== XMLHttpRequest.DONE) return;
            try {
                if (request.status !== 200) throw new Error(request.status === 401 ? "wrong key" : "no answer");
                const data = JSON.parse(request.responseText).data;
                openrouter = { left: data.limit_remaining ?? null, today: data.usage_daily ?? 0 };
                openrouterError = "";
            } catch (error) {
                openrouterError = error.message;
            }
        };
        request.open("GET", "https://openrouter.ai/api/v1/key");
        request.setRequestHeader("Authorization", "Bearer " + key);
        request.send();
    }
    FileView {
        path: ai.keyFile
        printErrors: false
        onLoaded: { ai.key = text().trim(); ai.refresh(); }
        onLoadFailed: { ai.key = ""; ai.openrouter = null; ai.openrouterError = ai.keyFile ? "no key file" : ""; }
    }
    Process {
        id: usage
        command: ["nice", "python3", Quickshell.shellPath("ai-usage")]
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    const found = JSON.parse(text);
                    ai.claude = found.claude;
                    ai.opencode = found.opencode;
                } catch (error) {
                    console.warn("ai-usage:", error);
                }
            }
        }
    }
    Timer { interval: 1000 * Math.max(30, Theme.number("shell", "ai_limits_interval", 300)); repeat: true; triggeredOnStart: true; running: true; onTriggered: ai.refresh() }

    property date now: new Date()
    readonly property int reset: claude?.reset ?? 0
    Timer {
        interval: 20000; repeat: true; running: ai.reset > 0
        onTriggered: {
            ai.now = new Date();
            if (ai.now.getTime() < ai.reset * 1000) return;
            ai.say("Claude: a new window", "The five hours are over (estimate)");
            ai.claude = Object.assign({}, ai.claude, { reset: 0 });
        }
    }
    function untilReset() {
        const minutes = Math.max(0, Math.ceil((reset * 1000 - now.getTime()) / 60000));
        return "~" + Qt.formatTime(new Date(reset * 1000), "HH:mm") + " (" + (minutes >= 60 ? Math.floor(minutes / 60) + "h " : "") + minutes % 60 + "m)";
    }
}
