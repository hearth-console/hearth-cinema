pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Kit

// A page of the menu, or several that take each other's place. It is made when it
// opens: what leaves is a still picture, which follows nothing any more. A finger
// finds it again as far down as it left it, if it says what its `scroller` is.
Passage {
    id: root

    required property Component content

    property Flickable scroller: null
    // How far down it is.
    readonly property real scrolled: scroller === null ? 0 : scroller.contentY - scroller.originY + scroller.topMargin
    // How far down a finger left each of them.
    readonly property var kept: ({})

    anchors.fill: parent

    onLeaving: {
        if (Touch.used)
            kept[followed] = scrolled;
        else
            delete kept[followed];
        scroller = null;
    }

    Scene {
        id: scene

        readonly property Flickable scroller: page.item?.scroller ?? null

        function restore() {
            const down = root.kept[showing] ?? 0;
            if (current && scroller !== null && Touch.used && down > 0)
                scroller.contentY = scroller.originY - scroller.topMargin + down;
        }

        ready: page.item?.ready ?? true
        patience: 200
        onScrollerChanged: {
            if (current)
                root.scroller = scroller;
        }

        Loader {
            id: page

            anchors.fill: parent
            active: scene.current
            sourceComponent: root.content
            onLoaded: scene.restore()
        }

        Connections {
            target: scene.scroller
            // As long as it comes: what it holds is still being measured.
            enabled: !scene.whole && !(scene.scroller?.moving ?? false)

            function onContentHeightChanged() {
                Qt.callLater(scene.restore);
            }
        }
    }
}
