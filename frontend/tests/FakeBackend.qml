// A stand-in for Backend.qml in the tests: the same two members (`state`, `sendCommand`), with
// the commands recorded so that a test can assert what the screen sent.
import QtQuick

QtObject {
    property var state: null
    property var commands: []

    function sendCommand(command: var): void {
        commands = commands.concat([command]);
    }
}
