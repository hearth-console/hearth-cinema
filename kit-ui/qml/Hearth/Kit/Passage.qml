import QtQuick
import Hearth.Kit

// Shows one Scene at a time. When `showing` changes, the next one comes in once
// it is ready, over the one before.
Item {
    id: root

    // Names what is shown; empty for nothing.
    required property string showing
    // The Scene of each.
    default property alias delegate: scenes.delegate
    // Each scene hides the whole of those before, which stay under it until it
    // is wholly there.
    property bool covers: false

    // The scene of `showing`.
    property int current: 0
    // The one on the screen, which waits for that.
    property Fading front: null
    // It is wholly there: with `covers`, nothing under it can be seen.
    readonly property bool whole: front !== null && front.whole

    property string followed

    // The scene that was current still has all of its content.
    signal leaving

    function follow() {
        if (showing === followed)
            return;
        leaving();
        followed = showing;
        current++;
        if (showing === "")
            front = null;
        else
            entries.append({
                number: current,
                showing: showing
            });
        // One that did not arrive is not waited for any more.
        Qt.callLater(tidy);
    }

    // Removes the scenes that can no longer be seen.
    function tidy() {
        let hidden = false;
        for (let index = entries.count - 1; index >= 0; index--) {
            const scene = scenes.itemAt(index) as Fading;
            if (hidden || entries.get(index).number !== current && !scene.shown && scene.opacity === 0)
                entries.remove(index);
            else if (covers && scene.whole)
                hidden = true;
        }
    }

    onShowingChanged: follow()
    Component.onCompleted: follow()

    ListModel {
        id: entries
    }

    Repeater {
        id: scenes

        model: entries
    }
}
