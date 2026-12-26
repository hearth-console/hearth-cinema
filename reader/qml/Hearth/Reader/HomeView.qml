pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// What there is to read: the series that has the focus, and the rows below, which
// push it out of the way in an upright window.
Fading {
    id: root

    required property Reader reader
    required property WindowMetrics metrics
    required property bool covered
    // What the menu takes at the top, and at the bottom.
    required property real headHeight
    required property real footHeight

    readonly property var view: reader.home
    readonly property var featured: reader.featured
    readonly property bool focused: !covered && !Touch.used
    readonly property real cardWidth: metrics.rowCardWidth((metrics.upright ? 250 : 200) * metrics.unit)
    readonly property real rowsTop: metrics.upright ? 0 : 480 * metrics.unit
    // Of an upright window: the room for the series, and how much of it has gone.
    readonly property real featuredHeight: Math.min(0.54 * height, 900 * metrics.unit)
    readonly property real scrolled: metrics.upright ? rows.contentY - rows.originY : 0
    // What the buttons take of it at the bottom.
    readonly property real hintsRoom: (Touch.used ? 48 : 110) * metrics.unit

    function heading(row: var): string {
        switch (row.about) {
        case "started":
            //: Comics that the reader has not finished.
            return qsTr("Continue reading");
        case "drives":
            return Words.onDrives();
        case "copies":
            //: Comics of a server that can be read without it.
            return qsTr("Downloaded");
        case "new":
            //: The last comics of a library of the server. %1 is its name.
            return qsTr("Recently added: %1").arg(row.name);
        case "category":
            return row.name;
        default:
            return "";
        }
    }

    Connections {
        target: root.reader
        enabled: root.shown

        // A finger goes back to the first row.
        function onReturned() {
            rows.rise();
        }
    }

    // What it tells about changes with the focus, but not each time that the view
    // is described again.
    readonly property string featuredKey: featured.key ?? ""
    readonly property string rested: `${view.waiting} ${featuredKey}`

    onRestedChanged: resting.restart()

    Timer {
        id: resting

        interval: Tokens.durationSlow
        running: true
        onTriggered: root.reader.rest()
    }

    FeaturedInfo {
        x: root.metrics.marginX
        y: root.headHeight + root.metrics.space6
        width: root.width - 2 * x
        visible: !root.metrics.upright
        featured: root.featured
        metrics: root.metrics
    }

    Waiting {
        anchors.centerIn: parent
        metrics: root.metrics
        expected: root.view.waiting && root.view.count === 0
    }

    FocusList {
        id: rows

        anchors.fill: parent
        anchors.topMargin: root.rowsTop
        anchors.bottomMargin: root.footHeight
        clip: !root.metrics.upright
        spacing: root.metrics.space4
        bottomMargin: root.metrics.upright ? root.hintsRoom : 0
        entries: root.view.count
        place: root.view.place
        // Under what the menu has at the top of an upright window.
        preferredHighlightBegin: {
            if (!root.metrics.upright)
                return 0;
            return place === 0 ? root.featuredHeight : 150 * root.metrics.unit;
        }
        preferredHighlightEnd: root.metrics.upright ? height - root.hintsRoom : 0
        header: root.metrics.upright ? head : null

        delegate: Loader {
            id: line

            required property int index

            readonly property var row: root.reader.homeEdition, root.view, root.reader.homeRowAt(index)
            readonly property bool current: root.focused && index === root.view.row

            width: rows.width
            // In a window that lies down, each row comes to the same line: the last
            // has nothing under it.
            height: !root.metrics.upright && index === rows.count - 1 ? Math.max(implicitHeight, rows.height) : implicitHeight
            sourceComponent: row.about === "notice" ? notice : cards

            Component {
                id: notice

                NoticeRow {
                    metrics: root.metrics
                    notice: line.row.notice ?? ""
                    server: line.row.server ?? ""
                    focused: line.current
                    onChosen: root.reader.choose(line.index, 0)
                }
            }

            Component {
                id: cards

                Column {
                    RowHeading {
                        width: line.width
                        metrics: root.metrics
                        text: root.heading(line.row)
                    }

                    CardRow {
                        width: line.width
                        height: root.cardWidth * 1.42 + root.metrics.space3 + 2 * root.metrics.captionLine
                        cardWidth: root.cardWidth
                        metrics: root.metrics
                        entries: line.row.count ?? 0
                        place: line.row.column ?? 0

                        delegate: CoverCard {
                            required property int index

                            readonly property bool started: line.row.about === "started"

                            width: root.cardWidth
                            metrics: root.metrics
                            card: root.reader.homeEdition, root.reader.homeCardAt(line.index, index)
                            focused: line.current && index === line.row.column
                            title: {
                                if (card.more)
                                    //: The last card of a row, which opens all the others.
                                    return qsTr("See all");
                                return (started ? card.series : card.title) ?? "";
                            }
                            subtitle: started ? Words.inSeries(card) : ""
                            onChosen: root.reader.choose(line.index, index)
                        }
                    }
                }
            }
        }
    }

    Component {
        id: head

        Item {
            width: rows.width
            height: root.featuredHeight

            Column {
                x: root.metrics.marginX
                anchors.bottom: parent.bottom
                anchors.bottomMargin: root.metrics.space5
                width: parent.width - 2 * x
                spacing: root.metrics.space5
                visible: root.featured.title !== undefined || root.featured.series !== undefined

                Row {
                    spacing: root.metrics.space5

                    Cover {
                        id: cover

                        // Between the menu and the button.
                        height: Math.min(568 * root.metrics.unit, root.featuredHeight - 142 * root.metrics.unit - 2 * root.metrics.space5 - root.metrics.buttonHeight)
                        width: height / 1.42
                        metrics: root.metrics
                        address: root.featured.cover ?? ""
                    }

                    FeaturedInfo {
                        anchors.bottom: parent.bottom
                        width: parent.parent.width - cover.width - parent.spacing
                        featured: root.featured
                        metrics: root.metrics
                    }
                }

                PillButton {
                    // What has the focus says it to a controller.
                    visible: Touch.used
                    width: parent.width
                    metrics: root.metrics
                    focused: true
                    text: root.featured.series !== undefined ? Words.toRead(root.featured) : qsTr("Open")

                    Tap {
                        onTapped: root.reader.choose(root.view.place, root.reader.homeRowAt(root.view.place).column ?? 0)
                    }
                }
            }
        }
    }
}
