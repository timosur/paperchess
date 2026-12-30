// The sign-in screen (lichess-auth, design decision 14), laid out at 1404×1872: the status, three
// steps, the QR code, the two addresses, the hint and the buttons. Nothing is animated and the QR
// code is drawn once: only the status line, the hint and the buttons change. It shows what the
// backend's `lichess` object says and sends `signInCancel` and `signIn`.
pragma ComponentBehavior: Bound
import QtQuick
import "Texts.js" as Texts

Rectangle {
    id: screen

    property var backend: null

    readonly property var gameState: backend && backend.state ? backend.state : null
    readonly property var info: gameState && gameState.lichess ? gameState.lichess : null
    readonly property bool open: gameState !== null && gameState.screen === "signIn" && info !== null
    readonly property bool failed: info !== null && info.retry === true
    readonly property bool exchanging: info !== null && info.phase === "signingIn"

    visible: open
    width: 1404
    height: 1872
    color: "white"

    function send(command: var): void {
        if (backend && gameState !== null)
            backend.sendCommand(command);
    }

    Text {
        objectName: "signInStatus"
        x: 24
        y: 0
        width: 1356
        height: 130
        verticalAlignment: Text.AlignVCenter
        wrapMode: Text.WordWrap
        font.pixelSize: 34
        elide: Text.ElideRight
        text: screen.info ? screen.info.status : ""
    }

    Text {
        objectName: "signInTitle"
        x: 24
        y: 130
        width: 1356
        height: 100
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 56
        font.bold: true
        text: Texts.signInTitle
    }

    Repeater {
        model: Texts.signInSteps

        Text {
            id: step

            required property string modelData
            required property int index

            objectName: "signInStep" + (index + 1)
            x: 24
            y: 230 + index * 46
            width: 1356
            height: 46
            verticalAlignment: Text.AlignVCenter
            font.pixelSize: 36
            text: step.modelData
        }
    }

    Text {
        objectName: "signInNote"
        x: 24
        y: 380
        width: 1356
        height: 90
        verticalAlignment: Text.AlignVCenter
        wrapMode: Text.WordWrap
        font.pixelSize: 30
        font.italic: true
        text: Texts.signInNote
    }

    QrCode {
        objectName: "signInQr"
        x: 415
        y: 520
        visible: key !== ""
        rows: screen.info ? screen.info.qr : []
    }

    Text {
        objectName: "signInWifiLabel"
        visible: screen.info !== null && screen.info.wifi !== null
        x: 24
        y: 1120
        width: 1356
        height: 44
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 34
        text: Texts.signInWifi
    }

    Text {
        objectName: "signInWifi"
        visible: screen.info !== null && screen.info.wifi !== null
        x: 24
        y: 1164
        width: 1356
        height: 90
        wrapMode: Text.WrapAnywhere
        font.family: "monospace"
        font.pixelSize: 34
        text: screen.info && screen.info.wifi ? screen.info.wifi : ""
    }

    // Only where the tablet has the USB address (the backend sends null elsewhere).
    Text {
        objectName: "signInUsbLabel"
        visible: screen.info !== null && screen.info.usb !== null
        x: 24
        y: 1270
        width: 1356
        height: 44
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 34
        text: Texts.signInUsb
    }

    Text {
        objectName: "signInUsb"
        visible: screen.info !== null && screen.info.usb !== null
        x: 24
        y: 1314
        width: 1356
        height: 90
        wrapMode: Text.WrapAnywhere
        font.family: "monospace"
        font.pixelSize: 34
        text: screen.info && screen.info.usb ? screen.info.usb : ""
    }

    Text {
        objectName: "signInHint"
        x: 24
        y: 1440
        width: 1356
        height: 180
        wrapMode: Text.WordWrap
        font.pixelSize: 30
        text: screen.info && screen.info.hint ? screen.info.hint : ""
    }

    ScreenButton {
        objectName: "signin-cancel"
        x: 24
        y: 1722
        width: 600
        height: 150
        active: screen.gameState !== null && !screen.exchanging
        label: Texts.cancel
        onClicked: screen.send({
                "cmd": "signInCancel"
            })
    }

    ScreenButton {
        objectName: "signin-retry"
        visible: screen.failed
        x: 648
        y: 1722
        width: 600
        height: 150
        active: screen.gameState !== null
        label: Texts.tryAgain
        onClicked: screen.send({
                "cmd": "signIn"
            })
    }
}
