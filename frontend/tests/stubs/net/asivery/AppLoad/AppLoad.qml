// A stand-in for the AppLoad QML module, for qmllint and qmltestrunner only: the real module
// (`net.asivery.AppLoad`) exists on the tablet inside AppLoad and is not shipped with the app.
// It has the parts of the API the app uses (design decision 3): `applicationID`,
// `messageReceived(type, contents)`, `sendMessage(type, contents)` and `terminate()`.
import QtQuick

Item {
    id: root

    property string applicationID: ""
    // Everything the app sent, as { type, contents }, for the tests to inspect.
    property var sent: []
    property bool terminated: false

    signal messageReceived(int type, string contents)

    function sendMessage(type: int, contents: string): void {
        sent = sent.concat([{
                    "type": type,
                    "contents": contents
                }]);
    }

    function terminate(): void {
        terminated = true;
    }
}
