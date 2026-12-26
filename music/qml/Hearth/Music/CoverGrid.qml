pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// A page of covers in lines, from one margin to the other.
Item {
    id: root

    required property Music music
    required property WindowMetrics metrics
    // What stands over the page at the bottom.
    required property real footHeight
    required property int entries
    // The card that has the focus.
    required property int place
    property alias delegate: grid.delegate

    // An upright window has less room for them, and a finger wants them large.
    readonly property real wanted: metrics.upright ? 300 * metrics.unit : metrics.libraryTile
    readonly property int columns: metrics.gridColumns(width, wanted, metrics.libraryGap)
    readonly property real cardWidth: metrics.gridTileWidth(width, wanted, metrics.libraryGap)
    readonly property Flickable scroller: grid

    onColumnsChanged: music.setColumns(columns)
    Component.onCompleted: {
        music.setColumns(columns);
        grid.follow();
        // It opens on the card that has the focus, even in the last line.
        if (place >= columns)
            grid.positionViewAtIndex(place, GridView.Center);
    }

    GridView {
        id: grid

        // The grid goes to the focus only when it changes: this sends it there from
        // wherever it is. Under a finger it stays there: what it opens takes the focus
        // where it was touched.
        function follow() {
            glide.halt();
            currentIndex = -1;
            currentIndex = Touch.used ? root.place : Qt.binding(() => root.place);
        }

        anchors.fill: parent
        // Between the menu and the hints. The whole page of an upright window scrolls.
        anchors.topMargin: root.metrics.upright ? 0 : 110 * root.metrics.unit
        anchors.bottomMargin: root.metrics.upright ? 0 : root.footHeight
        leftMargin: root.metrics.marginX
        // Else a rounding could leave the last column out.
        rightMargin: 0
        topMargin: root.metrics.upright ? 150 * root.metrics.unit : root.metrics.space4
        bottomMargin: root.metrics.upright ? root.footHeight : 0
        cellWidth: root.cardWidth + root.metrics.libraryGap
        cellHeight: root.cardWidth + root.metrics.space3 + 2 * root.metrics.captionLine + root.metrics.space5
        clip: !root.metrics.upright
        interactive: Touch.used
        model: root.entries
        // A new model sends the grid back to its start.
        onModelChanged: follow()
        highlightRangeMode: GridView.ApplyRange
        preferredHighlightBegin: topMargin
        preferredHighlightEnd: height - bottomMargin
        highlightMoveDuration: Tokens.durationSlow
        boundsBehavior: Flickable.DragOverBounds
        boundsMovement: Flickable.StopAtBounds
        contentItem.transform: Stretch {
            view: grid
        }

        Glide {
            id: glide

            view: grid
        }

        Connections {
            target: Touch

            // A finger may have left the focus out of sight.
            function onUsedChanged() {
                if (Touch.used)
                    grid.currentIndex = root.place;
                else
                    grid.follow();
            }
        }
    }
}
