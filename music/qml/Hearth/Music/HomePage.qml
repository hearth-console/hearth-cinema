pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// The album that has the focus, in words, and the rows at the bottom.
Item {
    id: root

    required property Music music
    required property WindowMetrics metrics

    required property real footHeight

    readonly property Flickable scroller: rows
    readonly property var browse: music.browse
    readonly property var featured: browse.featured
    readonly property real cardWidth: metrics.upright ? metrics.rowCardWidth(330 * metrics.unit) : metrics.libraryTile

    function heading(about: int): string {
        switch (about) {
        case Browse.Played:
            return qsTr("Recently played");
        case Browse.Downloaded:
            //: Albums that were copied from the server.
            return qsTr("Downloaded");
        default:
            return qsTr("Recently added");
        }
    }

    Column {
        x: root.metrics.marginX
        y: root.metrics.contentTop + root.metrics.space6
        width: root.width - 2 * x
        // There, no more is said than under each card.
        visible: !root.metrics.upright
        spacing: root.metrics.space2

        UiText {
            width: parent.width
            metrics: root.metrics
            textStyle: UiText.Display
            elide: Text.ElideRight
            text: Words.title(root.featured)
        }

        UiText {
            width: parent.width
            metrics: root.metrics
            textStyle: UiText.Caption
            color: Tokens.textSecondary
            elide: Text.ElideRight
            text: Words.about(root.featured)
        }
    }

    FocusList {
        id: rows

        readonly property real rowHeight: root.metrics.upright ? root.cardWidth + 200 * root.metrics.unit : 410 * root.metrics.unit

        anchors.fill: parent
        // An upright window scrolls as a whole.
        anchors.topMargin: root.metrics.upright ? 0 : 490 * root.metrics.unit
        anchors.bottomMargin: root.metrics.upright ? 0 : root.footHeight
        topMargin: root.metrics.upright ? 140 * root.metrics.unit : 0
        bottomMargin: root.metrics.upright ? root.footHeight : 0
        clip: !root.metrics.upright
        entries: root.browse.rows
        place: root.browse.row
        preferredHighlightBegin: topMargin
        preferredHighlightEnd: root.metrics.upright ? height - bottomMargin : rowHeight
        // The last row comes to the top too, where there is no room for two.
        footer: Item {
            width: 1
            height: root.metrics.upright ? 0 : rows.height - rows.rowHeight
        }

        delegate: Column {
            id: line

            required property int index

            readonly property bool current: index === root.browse.row
            readonly property var row: root.music.edition, root.music.rowAt(index)
            readonly property int column: root.browse, root.music.columnOf(index)

            width: rows.width
            height: rows.rowHeight
            opacity: current || Touch.used || root.metrics.upright ? 1 : 0.45

            Behavior on opacity {
                NumberAnimation {
                    duration: Tokens.durationBase
                }
            }

            RowHeading {
                width: parent.width
                metrics: root.metrics
                text: root.heading(line.row.about)
            }

            CardRow {
                width: parent.width
                height: rows.rowHeight - 80 * root.metrics.unit
                cardWidth: root.cardWidth
                metrics: root.metrics
                entries: line.row.count ?? 0
                place: line.column

                delegate: CoverCard {
                    required property int index

                    readonly property var album: root.music.edition, root.music.cardAt(line.index, index)

                    width: root.cardWidth
                    metrics: root.metrics
                    cover: album.cover ?? ""
                    title: Words.title(album)
                    subtitle: root.metrics.upright ? Words.artist(album) : ""
                    downloaded: album.downloaded === true
                    focused: !root.browse.inMenu && line.current && index === line.column
                    onChosen: root.music.touch(Touching.Card, line.index, index)
                    onHeld: root.music.hold(Touching.Card, line.index, index)
                }
            }
        }
    }
}
