import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// Covers in lines, from one margin to the other, and down to the edge of the
// screen.
GridView {
    id: root

    required property Reader reader
    required property WindowMetrics metrics
    // How many covers there are, and the one that has the focus.
    required property int entries
    required property int place
    // How far down the view this one was when a finger chose it: not a number if
    // none did.
    property real leftAt: NaN
    // The first cover that a finger left on the screen; -1 before.
    property int keptAt: -1

    readonly property alias slides: glide.slides

    // The least width of a cover: three fit across a phone.
    readonly property real leastWidth: metrics.upright ? 180 * metrics.unit : metrics.libraryTile
    readonly property int columns: metrics.gridColumns(width, leastWidth, metrics.libraryGap)
    readonly property real cardWidth: metrics.gridTileWidth(width, leastWidth, metrics.libraryGap)

    leftMargin: metrics.marginX
    // Else a rounding could leave the last column out.
    rightMargin: 0
    topMargin: metrics.space4
    bottomMargin: metrics.space7 + metrics.space6 + SafeArea.bottom
    cellWidth: cardWidth + metrics.libraryGap
    cellHeight: Math.round(1.42 * cardWidth) + metrics.space3 + 2 * metrics.captionLine + metrics.space5
    clip: true
    // It grows without the grid starting again under the finger.
    model: ListModel {
        id: cells
    }
    highlightRangeMode: GridView.ApplyRange
    preferredHighlightBegin: metrics.space4
    preferredHighlightEnd: height - bottomMargin
    highlightMoveDuration: Tokens.durationSlow
    boundsBehavior: Flickable.DragOverBounds
    boundsMovement: Flickable.StopAtBounds
    contentItem.transform: Stretch {
        view: root
    }

    Glide {
        id: glide

        view: root
    }

    function fill() {
        if (entries < cells.count)
            cells.remove(entries, cells.count - entries);
        else if (entries > cells.count)
            cells.append(Array.from({
                length: entries - cells.count
            }, () => ({})));
        // It refuses a place that it does not have yet.
        seat();
    }

    // Under a finger the grid stays there: what it opens takes the focus where it
    // was touched.
    function seat() {
        currentIndex = Touch.used ? place : Qt.binding(() => root.place);
    }

    // The grid goes to the focus only when it changes: this sends it there from
    // wherever it is.
    function follow() {
        currentIndex = -1;
        seat();
    }

    function keep() {
        keptAt = indexAt(0, contentY + preferredHighlightBegin + cellHeight / 2);
    }

    // Has this cover so far down the view, or as near as the ends let it.
    function show(index: int, down: real) {
        // Its lines have the height that they have now.
        forceLayout();
        positionViewAtIndex(index, GridView.Beginning);
        contentY -= down;
        returnToBounds();
    }

    // It opens where it was left.
    function open() {
        follow();
        keptAt = -1;
        if (leftAt > -cellHeight && leftAt < height) {
            show(place, leftAt);
            keep();
        }
    }

    // A finger sends the grid back to its start.
    function rise() {
        glide.rise();
    }

    // The window has turned: what was on the screen, or has the focus, still is.
    function settle() {
        if (!Touch.used)
            follow();
        else if (keptAt >= 0)
            show(keptAt, preferredHighlightBegin);
    }

    onEntriesChanged: fill()
    onSlidesChanged: {
        if (!slides)
            keep();
    }
    onColumnsChanged: reader.setColumns(columns)
    Window.onWidthChanged: Qt.callLater(settle)
    Component.onCompleted: {
        reader.setColumns(columns);
        fill();
        open();
    }

    Connections {
        target: Touch

        // A finger may have left the focus out of sight.
        function onUsedChanged() {
            if (Touch.used)
                root.seat();
            else
                root.follow();
        }
    }
}
