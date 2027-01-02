// The one Back button of the header (menu-navigation, design decision 2; icon-set: 12 px of
// white above the header's 3 px line): x 24, y 12, 200 × 121 px, the arrow icon `back.png`
// at y 12 above the label `Back`. `state` is the backend's `back` field: `none` (not drawn,
// only on Home), `active`, `inactive` (grey, a tap sends nothing).
import QtQuick
import "Texts.js" as Texts

ScreenButton {
    id: root

    property string state: "none"

    objectName: "backButton"
    x: 24
    y: 12
    width: 200
    height: 121
    visible: state !== "none"
    active: state === "active"
    label: Texts.buttonBack
    icon: "back.png"
}
