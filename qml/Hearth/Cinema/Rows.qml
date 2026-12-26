pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// The rows of a page, the one that has the focus at the top.
FocusList {
    id: root

    required property Browser browser
    required property WindowMetrics metrics
    // Otherwise the menu has the focus.
    required property bool focused

    // Of what is above the first row, seen with it.
    property real headHeight: 0

    readonly property real posterWidth: metrics.rowCardWidth((metrics.upright ? 250 : 200) * metrics.unit)
    readonly property real posterHeight: 1.42 * posterWidth
    readonly property real rowHeight: posterHeight + 126 * metrics.unit

    function heading(row: var): string {
        switch (row.about) {
        case Browse.Started:
            //: Films and series that the viewer has not finished.
            return qsTr("Continue watching");
        case Browse.Together:
            //: Films that neither the viewer nor %1, someone else, has watched.
            return qsTr("For you and %1").arg(row.subject);
        case Browse.New:
            return qsTr("Recently added");
        case Browse.OnConsole:
            //: Films and series copied from the server.
            return qsTr("Downloaded");
        case Browse.OnDrive:
            //: Films and series of a drive plugged into the device.
            return qsTr("On the USB drive");
        case Browse.Like:
            //: %1 is the title of a film or a series.
            return qsTr("Because you watched %1").arg(row.subject);
        case Browse.Genre:
            return row.subject;
        case Browse.ShortFilms:
            //: Films that do not last long.
            return qsTr("For a short evening");
        case Browse.NeverWatched:
            return qsTr("Never watched");
        case Browse.WatchedLongAgo:
            //: Films and series that the viewer watched long ago.
            return qsTr("Watch again");
        case Browse.AllFilms:
            return qsTr("All films");
        case Browse.AllSeries:
            return qsTr("All series");
        default:
            return "";
        }
    }

    clip: !metrics.upright
    entries: browser.edition > 0 ? browser.rowCount() : 0
    place: browser.row
    // What the menu has at the top of an upright window.
    edge: metrics.upright ? 150 * metrics.unit : 0
    preferredHighlightBegin: metrics.upright && place === 0 ? headHeight : edge
    preferredHighlightEnd: metrics.upright ? height : rowHeight
    // The last row comes to the top too.
    footer: Item {
        width: 1
        height: root.metrics.upright ? root.metrics.space5 : root.height - root.rowHeight
    }

    delegate: Column {
        id: line

        required property int index

        readonly property bool current: index === root.browser.row
        readonly property var row: root.browser.edition > 0 ? root.browser.rowAt(index) : ({})
        readonly property int column: {
            if (current)
                return root.browser.column;
            return root.browser.edition > 0 ? root.browser.columnOf(index) : 0;
        }
        readonly property bool wide: row.about === Browse.Started

        width: root.width
        // Rows of one height only when the first one on the screen has the focus.
        height: root.metrics.upright ? cards.y + cards.height + (wide ? 122 : 80) * root.metrics.unit : root.rowHeight
        opacity: current || Touch.used ? 1 : 0.45

        Behavior on opacity {
            NumberAnimation {
                duration: Tokens.durationBase
            }
        }

        RowHeading {
            width: parent.width
            text: root.heading(line.row)
            metrics: root.metrics
        }

        CardRow {
            id: cards

            width: parent.width
            height: line.wide ? 220 / 392 * cardWidth : root.posterHeight
            cardWidth: line.wide ? root.metrics.rowCardWidth(392 * root.metrics.unit) : root.posterWidth
            metrics: root.metrics
            entries: line.row.count ?? 0
            place: line.column

            delegate: Loader {
                id: card

                required property int index

                readonly property bool focused: root.focused && line.current && index === root.browser.column
                readonly property var title: root.browser.edition > 0 ? root.browser.titleAt(line.index, index) : ({})

                width: cards.cardWidth
                height: cards.height
                sourceComponent: line.wide ? started : poster

                Tap {
                    onTapped: root.browser.touch(Browse.TitleCard, line.index, card.index)
                    onLongPressed: root.browser.hold(Browse.TitleCard, line.index, card.index)
                }

                Component {
                    id: poster

                    PosterCard {
                        title: card.title
                        focused: card.focused
                        metrics: root.metrics
                    }
                }

                Component {
                    id: started

                    StartedCard {
                        title: card.title
                        started: root.browser.edition > 0 ? root.browser.startedAt(card.index) : ({})
                        focused: card.focused
                        metrics: root.metrics
                    }
                }
            }
        }
    }
}
