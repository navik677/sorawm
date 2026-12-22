// Synchronised lyrics of the current song: a .lrc file beside it, or lrclib.net
// when `[shell] lyrics = true`. Works only while `active`.
pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

Singleton {
    id: lyrics
    property bool active: false
    /// [{ time (seconds), text }], in order. Empty without lyrics.
    property var lines: []
    /// The line being sung; -1 before the first one.
    property int current: -1

    readonly property var player: Media.player
    readonly property string title: player?.trackTitle ?? ""
    readonly property string artist: player?.trackArtist ?? ""
    readonly property string file: {
        const url = String(player?.metadata["xesam:url"] ?? "");
        return url.startsWith("file:///") ? decodeURIComponent(url.slice(7)).replace(/\.[^./]*$/, ".lrc") : "";
    }
    readonly property string song: active && title ? [artist, title, player?.trackAlbum ?? "", file].join("\n") : ""
    /// Song -> lines, for as long as the shell runs.
    property var known: ({})
    /// Counts the questions: answers for an older song are dropped.
    property int question: 0

    onSongChanged: if (song) settle.restart()
    // Players change title, artist and length one after the other.
    Timer { id: settle; interval: 300; onTriggered: lyrics.find() }

    function find() {
        question++;
        lines = known[song] ?? [];
        current = -1;
        if (!song || known[song]) return;
        if (file) beside.running = true; else ask();
    }
    function use(found, asked) {
        if (asked !== question) return;
        known[song] = found;
        lines = found;
        follow();
    }

    function parse(text) {
        const found = [];
        // Positive: the lyrics come sooner.
        const offset = Number((text.match(/^\s*\[offset:\s*([+-]?\d+)\s*\]/im) ?? [])[1] ?? 0) / 1000;
        for (const line of text.split("\n")) {
            const stamps = line.match(/\[\d+:\d+(?:[.:]\d+)?\]/g) ?? [];
            // Some files also time every word.
            const words = line.replace(/\[[^\]]*\]/g, "").replace(/<\d+:[\d.:]+>/g, "").trim();
            for (const stamp of stamps) {
                const [minutes, ...seconds] = stamp.slice(1, -1).split(":");
                found.push({ time: Math.max(0, minutes * 60 + Number(seconds.join(".")) - offset), text: words });
            }
        }
        return found.sort((a, b) => a.time - b.time);
    }

    Process {
        id: beside
        command: ["head", "-c", "200000", "--", lyrics.file]
        stderr: StdioCollector {}
        stdout: StdioCollector { id: content }
        onExited: {
            const found = lyrics.parse(content.text);
            if (found.length) lyrics.use(found, lyrics.question); else lyrics.ask();
        }
    }

    function get(path, values, done) {
        const query = Object.keys(values).filter(key => values[key]).map(key => key + "=" + encodeURIComponent(values[key])).join("&");
        const request = new XMLHttpRequest();
        request.onreadystatechange = () => {
            if (request.readyState !== XMLHttpRequest.DONE) return;
            let answer = null;
            try { if (request.status === 200) answer = JSON.parse(request.responseText); } catch (error) { console.warn("lyrics:", error); }
            // 404 is an answer, no connection is none: ask again next time.
            done(answer, request.status === 200 || request.status === 404);
        };
        request.open("GET", "https://lrclib.net/api/" + path + "?" + query);
        request.setRequestHeader("User-Agent", "sora-shell");
        request.send();
    }
    function ask() {
        const asked = question;
        if (!Theme.lyrics) return;
        const length = player?.lengthSupported ? player.length : 0;
        // Titles of videos carry more than the name of the song.
        const name = title.replace(/[(\[【][^)\]】]*(official|video|lyric|audio|visuali[sz]er|\bmv\b|\bhd\b|\b4k\b)[^)\]】]*[)\]】]/gi, "").trim() || title;
        const close = song => song.syncedLyrics && (length <= 0 || Math.abs(song.duration - length) <= 3);
        const searches = [{ track_name: name, artist_name: artist }, { q: name }, { q: artist + " " + name }];
        // A wrong song is worse than none: a search by words needs the length.
        const usable = length > 0 ? searches : searches.slice(0, 1);
        const next = sure => {
            if (asked !== question) return;
            const search = usable.shift();
            if (!search) { if (sure) use([], asked); return; }
            get("search", search, (answer, reached) => {
                const song = (Array.isArray(answer) ? answer : []).filter(close)
                    .sort((a, b) => Math.abs(a.duration - length) - Math.abs(b.duration - length))[0];
                if (song) use(parse(song.syncedLyrics), asked); else next(sure && reached);
            });
        };
        next(true);
    }

    function follow() {
        const now = player?.position ?? 0;
        // A little early: reading takes a moment.
        let at = lines.findIndex(line => line.time > now + 0.15);
        current = (at < 0 ? lines.length : at) - 1;
    }
    Timer { interval: 80; repeat: true; triggeredOnStart: true; running: lyrics.active && lyrics.lines.length > 0; onTriggered: lyrics.follow() }
}
