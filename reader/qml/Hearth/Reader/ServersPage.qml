import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// The servers that the reader is signed in to.
Item {
    id: root

    required property Reader reader
    required property WindowMetrics metrics
    required property bool covered

    readonly property var view: reader.servers
    readonly property string name: qsTr("Servers")
    readonly property Flickable scroller: list

    ServerList {
        id: list

        anchors.top: parent.top
        anchors.topMargin: root.metrics.contentTop
        anchors.bottom: parent.bottom
        x: root.metrics.lineX
        width: root.metrics.upright ? root.width - 2 * x : Math.min(1290 * root.metrics.unit, root.width - 2 * x)
        bottomMargin: 110 * root.metrics.unit
        clip: true
        metrics: root.metrics
        servers: root.view.servers
        place: root.view.focus ?? 0
        focusShown: !root.covered && !Touch.used
        onChosen: index => root.reader.choose(index, 0)
    }

    Hints {
        reader: root.reader
        metrics: root.metrics
        hints: [
            {
                button: HintBar.Back,
                label: qsTr("Back")
            },
            {
                button: HintBar.Accept,
                label: qsTr("Choose")
            }
        ]
    }
}
