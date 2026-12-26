import QtQuick
import Hearth.Design
import Hearth.Kit

// A list that slides under the focus, which the state of the application moves.
ListView {
    id: root

    // How many entries there are, and the one that has the focus.
    required property int entries
    required property int place
    // What covers its start: the entries are seen after it.
    property real edge: orientation === ListView.Horizontal ? leftMargin : topMargin
    // The first one that was seen where a finger left it; -1 before.
    property int keptAt: -1
    readonly property alias slides: glide.slides

    // Where it is, whoever moved it.
    function halt() {
        glide.halt();
        cancelFlick();
    }

    // A finger sends the list back to its start.
    function rise() {
        glide.rise();
    }

    // Sends the list to the focus from wherever it is, and then where it goes. Under
    // a finger the list stays there: what it opens takes the focus where it was
    // touched.
    function follow() {
        glide.halt();
        currentIndex = -1;
        currentIndex = Touch.used ? place : Qt.binding(() => root.place);
    }

    function entryAt(along: real): int {
        return orientation === ListView.Horizontal ? indexAt(along, 0) : indexAt(0, along);
    }

    function keep() {
        const from = edge + (orientation === ListView.Horizontal ? contentX : contentY);
        const at = entryAt(from);
        // Between two of them, or before all.
        keptAt = at >= 0 ? at : Math.max(0, entryAt(from + spacing));
    }

    // The window has turned: what was on the screen, or has the focus, still is.
    function settle() {
        if (!Touch.used || keptAt < 0) {
            follow();
        } else {
            let before = edge;
            if (keptAt === 0) {
                // With what stands over the entries, and the margin alone before it.
                positionViewAtBeginning();
                before = orientation === ListView.Horizontal ? leftMargin : topMargin;
            } else {
                positionViewAtIndex(keptAt, ListView.Beginning);
            }
            if (orientation === ListView.Horizontal)
                contentX -= before;
            else
                contentY -= before;
            returnToBounds();
        }
    }

    Component.onCompleted: follow()
    Window.onWidthChanged: Qt.callLater(settle)
    onSlidesChanged: {
        if (!slides)
            keep();
    }

    boundsBehavior: Flickable.DragOverBounds
    boundsMovement: Flickable.StopAtBounds
    contentItem.transform: Stretch {
        view: root
    }

    Glide {
        id: glide

        view: root
    }

    model: root.entries
    // A new model sends the list back to its start.
    onModelChanged: {
        keptAt = -1;
        follow();
    }
    highlightRangeMode: ListView.ApplyRange
    // What comes next is read before it is seen.
    cacheBuffer: Math.max(0, orientation === ListView.Horizontal ? width : height)
    highlightMoveDuration: Tokens.durationSlow
    highlightMoveVelocity: -1

    Connections {
        target: Touch

        // A finger may have left the focus out of sight.
        function onUsedChanged() {
            if (Touch.used)
                root.currentIndex = root.place;
            else
                root.follow();
        }
    }
}
