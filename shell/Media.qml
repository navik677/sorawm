// The player that counts: the chosen one, else the one that plays, or the first one.
pragma Singleton
import Quickshell
import Quickshell.Services.Mpris
import QtQuick

Singleton {
    id: media
    /// playerctld only repeats another one.
    readonly property var players: Mpris.players.values.filter(player => !player.dbusName.endsWith(".playerctld"))
    /// D-Bus name of the player somebody chose; counts as long as it runs.
    property string chosen: ""
    readonly property MprisPlayer player: players.find(player => player.dbusName === chosen) ?? players.find(player => player.isPlaying) ?? players[0] ?? null

    function choose(player) { chosen = chosen === player.dbusName ? "" : player.dbusName; }
    function next() {
        if (players.length) chosen = players[(players.indexOf(player) + 1) % players.length].dbusName;
        return player?.identity ?? "";
    }
}
