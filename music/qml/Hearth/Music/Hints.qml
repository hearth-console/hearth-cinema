import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// What the buttons do. A finger needs none, and what stands over the pages has its
// own.
HintBar {
    id: root

    required property Music music

    // What pauses the song, or has it go on.
    readonly property string toggle: music.playing ? qsTr("Pause") : qsTr("Listen")

    function hint(button: int, label: string): var {
        return {
            button: button,
            label: label
        };
    }

    anchors.right: parent.right
    anchors.rightMargin: metrics.marginX
    visible: !Touch.used && music.question === Playing.Nothing && music.options.choices === undefined && !Updates.open
    buttonLabels: music.buttonLabels
    confirmsRight: music.confirmsRight
}
