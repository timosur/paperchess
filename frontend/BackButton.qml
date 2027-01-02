// The one Back button of the header (menu-navigation, design decision 2): x 24, y 4,
// 200 × 140 px, the arrow icon `back.png` above the label `Back`. `state` is the backend's
// `back` field: `none` (not drawn, only on Home), `active`, `inactive` (grey, a tap sends
// nothing).
import QtQuick
import "Texts.js" as Texts

ScreenButton {
    id: root

    property string state: "none"

    objectName: "backButton"
    x: 24
    y: 4
    width: 200
    height: 140
    visible: state !== "none"
    active: state === "active"
    label: Texts.buttonBack
    icon: "back.png"
}
