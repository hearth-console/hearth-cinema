import QtQuick
import Hearth.Design
import Hearth.Kit

// What a Passage shows. Once another takes its place it is a still picture:
// what it was bound to is already about the other.
Fading {
    id: root

    required property int number
    required property string showing
    // Whether all of it can be drawn.
    property bool ready: true
    // How long the one before waits for that, in milliseconds; 0 for as long as
    // it takes.
    property int patience: 400

    readonly property Passage passage: parent as Passage
    readonly property bool current: passage !== null && number === passage.current
    property bool late: false
    property bool arrived: false

    function arrive() {
        if (!current || !ready && !late)
            return;
        passage.front = root;
        arrived = true;
    }

    anchors.fill: parent
    z: number
    enabled: current
    shown: arrived && passage !== null && (passage.front === root || passage.covers && passage.front !== null)
    layer.enabled: true
    layer.live: current

    // Once the rest of what it is bound to has followed `showing`.
    onReadyChanged: Qt.callLater(arrive)
    onLateChanged: arrive()
    onSettled: Qt.callLater(passage.tidy)
    Component.onCompleted: Qt.callLater(arrive)

    Timer {
        interval: root.patience
        running: root.patience > 0 && root.current && !root.ready
        onTriggered: root.late = true
    }
}
