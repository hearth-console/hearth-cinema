import QtQuick
import Hearth.Design
import Hearth.Kit

// What the buttons do now, at the bottom right.
HintBar {
    id: root

    // Empty for a button that does nothing, or needs no word.
    required property string accept
    required property string back
    // Of what has the focus; empty when it has none.
    property string options

    // There is something to tell.
    property bool wanted: true
    // What the menu takes at the bottom.
    property real footHeight: 0

    // What it takes at the bottom of a page that goes down to there.
    readonly property real room: Touch.used ? 0 : metrics.marginBottom + height + metrics.space3

    visible: wanted && !Touch.used

    anchors.bottomMargin: metrics.marginBottom + footHeight
    anchors.right: parent.right
    anchors.rightMargin: metrics.marginX
    hints: [
        {
            button: HintBar.Menu,
            label: root.options
        },
        {
            button: HintBar.Back,
            label: root.back
        },
        {
            button: HintBar.Accept,
            label: root.accept
        }
    ].filter(hint => hint.label !== "")
}
