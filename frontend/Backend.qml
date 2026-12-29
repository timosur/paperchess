// The only file that talks to AppLoad. Everything else uses `sendCommand(command)` and the
// `state` property (with its `stateChanged` signal), so the rest of the frontend can be tested
// with a stand-in that has the same two members. The messages are in design decision 9.
import QtQuick
import net.asivery.AppLoad 1.0

Item {
    id: root

    // The last state message of the backend (an object), or null before the first one.
    property var state: null
    property string applicationID: "paperchess"

    // Message types of the app (design decisions 3 and 9).
    readonly property int typeCommand: 1
    readonly property int typeState: 2

    visible: false

    function sendCommand(command: var): void {
        loader.sendMessage(typeCommand, JSON.stringify(command));
    }

    // The contents are untrusted: anything that is not a JSON object is ignored.
    function handleMessage(type: int, contents: string): void {
        if (type !== typeState)
            return;
        try {
            const parsed = JSON.parse(contents);
            if (parsed !== null && typeof parsed === "object" && !Array.isArray(parsed))
                state = parsed;
        } catch (e) {
            // not JSON: ignore it
        }
    }

    AppLoad {
        id: loader

        applicationID: root.applicationID
        onMessageReceived: (type, contents) => root.handleMessage(type, contents)
    }

    Component.onCompleted: sendCommand({
            "cmd": "state"
        })
}
