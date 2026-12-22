// Asks for the password when a program wants to do something as administrator.
// Another polkit agent that is already running keeps the job.
import Quickshell.Services.Polkit
import QtQuick

Item {
    PolkitAgent { id: agent; path: "/org/sora/shell/polkit" }
    AuthDialog { flow: agent.flow }
}
