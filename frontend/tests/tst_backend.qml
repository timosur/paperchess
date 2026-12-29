pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import ".."
import "Helpers.js" as H

TestCase {
    id: testCase

    name: "Backend"
    when: windowShown
    visible: true

    Component {
        id: backendComponent

        Backend {}
    }

    SignalSpy {
        id: changes

        signalName: "stateChanged"
    }

    function makeBackend() {
        const backend = createTemporaryObject(backendComponent, testCase);
        verify(backend !== null, "Backend.qml did not load");
        return backend;
    }

    // Backend.qml has one AppLoad child, the stub of the tests.
    function loaderOf(backend) {
        return backend.children[0];
    }

    function test_asks_for_the_state_at_start_and_sends_commands_as_type_1_json() {
        const backend = makeBackend();
        const loader = loaderOf(backend);
        compare(loader.applicationID, "paperchess");
        compare(loader.sent.length, 1);
        compare(loader.sent[0].type, 1);
        compare(JSON.parse(loader.sent[0].contents), {
                "cmd": "state"
            });
        backend.sendCommand({
                "cmd": "move",
                "from": "e2",
                "to": "e4"
            });
        compare(loader.sent.length, 2);
        compare(loader.sent[1].type, 1);
        compare(JSON.parse(loader.sent[1].contents), {
                "cmd": "move",
                "from": "e2",
                "to": "e4"
            });
    }

    function test_state_messages_replace_the_state_and_signal_it() {
        const backend = makeBackend();
        const loader = loaderOf(backend);
        compare(backend.state, null);
        changes.target = backend;
        changes.clear();
        loader.messageReceived(2, JSON.stringify(H.state({
                    "status": "hello"
                })));
        compare(changes.count, 1);
        compare(backend.state.status, "hello");
        compare(backend.state.fen, H.START_FEN);
    }

    function test_other_message_types_and_garbage_are_ignored() {
        const backend = makeBackend();
        const loader = loaderOf(backend);
        loader.messageReceived(2, JSON.stringify(H.state({
                    "status": "kept"
                })));
        for (const bad of ["not json", "[1,2]", "null", "42", "\"text\"", "", "{", "{\"a\":"])
            loader.messageReceived(2, bad);
        loader.messageReceived(3, JSON.stringify({
                "event": "engineMoved"
            }));
        loader.messageReceived(1, JSON.stringify({
                "status": "wrong type"
            }));
        loader.messageReceived(-2, "1");
        compare(backend.state.status, "kept");
    }
}
