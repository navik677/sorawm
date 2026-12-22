// The player that counts: the one that plays, or the first one.
pragma Singleton
import Quickshell
import Quickshell.Services.Mpris
import QtQuick

Singleton {
    readonly property MprisPlayer player: Mpris.players.values.find(player => player.isPlaying) ?? Mpris.players.values[0] ?? null
}
