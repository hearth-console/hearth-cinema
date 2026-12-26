pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// The titles of a page in lines, the one that has the focus at the top.
GridView {
    id: root

    required property Browser browser
    required property WindowMetrics metrics
    // How wide it may be.
    required property real room
    // A title has the focus.
    required property bool focused

    // The page that it is on, which another may already replace.
    required property int page

    // Three fit across a phone.
    readonly property real leastWidth: (metrics.upright ? 200 : 240) * metrics.unit
    readonly property int columns: Math.max(1, Math.floor((room - 2 * ringRoom + gap) / (leastWidth + gap)))
    // Around the grid, for the ring of a title, which must not be cut.
    readonly property real ringRoom: 20 * metrics.unit
    readonly property real gap: metrics.homeTileGap
    readonly property real cardWidth: (room - 2 * ringRoom + gap) / columns - gap

    // The first title on the screen where a finger left the grid; -1 before.
    property int keptAt: -1

    // These two are as those of FocusList.
    function follow() {
        glide.halt();
        currentIndex = -1;
        currentIndex = Touch.used ? browser.gridPlace : Qt.binding(() => browser.gridPlace);
    }

    function settle() {
        if (!Touch.used || keptAt < 0) {
            follow();
            return;
        }
        // Its lines have the height that they have now.
        forceLayout();
        positionViewAtIndex(keptAt, GridView.Beginning);
        contentY -= ringRoom;
        returnToBounds();
    }

    onColumnsChanged: browser.setColumns(page, columns)
    Component.onCompleted: {
        browser.setColumns(page, columns);
        follow();
    }
    Window.onWidthChanged: Qt.callLater(settle)

    width: ringRoom + columns * cellWidth
    leftMargin: ringRoom
    // Else a rounding could leave the last column out.
    rightMargin: -gap
    topMargin: ringRoom
    cellWidth: cardWidth + gap
    cellHeight: 1.42 * cardWidth + gap
    clip: true
    boundsBehavior: Flickable.DragOverBounds
    boundsMovement: Flickable.StopAtBounds
    contentItem.transform: Stretch {
        view: root
    }

    Glide {
        id: glide

        view: root
        onSlidesChanged: {
            if (!slides)
                root.keptAt = root.indexAt(0, root.contentY + root.ringRoom + root.cellHeight / 2);
        }
    }

    model: browser.edition > 0 ? browser.gridCount() : 0
    // A new model sends the grid back to its start.
    onModelChanged: {
        keptAt = -1;
        follow();
    }
    highlightRangeMode: GridView.ApplyRange
    cacheBuffer: Math.max(0, height)
    preferredHighlightBegin: ringRoom
    preferredHighlightEnd: ringRoom + cellHeight
    highlightMoveDuration: Tokens.durationSlow
    // The last line comes to the top too.
    footer: Item {
        width: 1
        height: root.height - root.ringRoom - root.cellHeight
    }

    Connections {
        target: Touch

        function onUsedChanged() {
            if (Touch.used)
                root.currentIndex = root.browser.gridPlace;
            else
                root.follow();
        }
    }

    delegate: Item {
        id: cell

        required property int index

        width: root.cellWidth
        height: root.cellHeight

        PosterCard {
            width: root.cardWidth
            height: parent.height - root.gap
            title: root.browser.edition > 0 ? root.browser.gridAt(cell.index) : ({})
            focused: root.focused && cell.index === root.browser.gridPlace
            metrics: root.metrics

            Tap {
                onTapped: root.browser.touch(Browse.GridCard, 0, cell.index)
                onLongPressed: root.browser.hold(Browse.GridCard, 0, cell.index)
            }
        }
    }

    // The hints are read over it.
    Rectangle {
        parent: root
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: 140 * root.metrics.unit
        gradient: Gradient {
            GradientStop {
                position: 0
                color: Qt.alpha(Tokens.bgBase, 0)
            }
            GradientStop {
                position: 0.5
                color: Tokens.bgBase
            }
        }
    }
}
