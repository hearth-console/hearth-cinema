import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// A series: what it is, where to go on, and all its books.
Item {
    id: root

    required property Reader reader
    required property WindowMetrics metrics
    required property bool covered

    readonly property var view: reader.series
    readonly property bool focused: !covered && !Touch.used
    readonly property bool ready: !view.waiting
    readonly property Flickable scroller: books
    // The button has the focus, and not a book.
    readonly property int focusAt: view.focus
    readonly property bool atTop: focusAt < 0

    // What the books take of the top of the screen, under the bar of the system.
    readonly property real above: metrics.upright ? SafeArea.top : 0

    function stayAtTop() {
        if (atTop && !books.slides && !rise.running)
            books.contentY = books.originY;
    }

    onAtTopChanged: {
        if (atTop)
            rise.restart();
    }

    Connections {
        target: Touch

        // A finger may have left the buttons out of sight.
        function onUsedChanged() {
            if (!Touch.used && root.atTop)
                rise.restart();
        }
    }

    // It opens at its top, and does not go there.
    Component.onCompleted: rise.stop()

    // Beside the main button.
    function copies(): var {
        switch (view.copies) {
        case "missing":
            return {
                icon: Icons.path("download-simple"),
                //: Copies the books of a series from its server.
                label: qsTr("Download")
            };
        case "pending":
            return {
                icon: Icons.path("x"),
                label: qsTr("Cancel")
            };
        default:
            return {
                icon: Icons.path("check"),
                label: qsTr("Downloaded")
            };
        }
    }

    readonly property bool hasCopies: view.copies !== undefined && view.count > 0

    CoverGrid {
        id: books

        anchors.fill: parent
        anchors.topMargin: -root.above
        anchors.bottomMargin: -SafeArea.bottom
        reader: root.reader
        metrics: root.metrics
        entries: root.view.count
        place: Math.max(0, root.focusAt)
        highlightRangeMode: root.atTop ? GridView.NoHighlightRange : GridView.ApplyRange
        topMargin: 0
        // Out of the shade.
        preferredHighlightBegin: root.metrics.upright ? 150 * root.metrics.unit + root.above : root.metrics.space4
        // The grid moves when its books come, or when what tells about the
        // series grows.
        onCountChanged: Qt.callLater(root.stayAtTop)
        onOriginYChanged: Qt.callLater(root.stayAtTop)

        NumberAnimation on contentY {
            id: rise

            running: false
            to: books.originY
            duration: Tokens.durationSlow
            easing.type: Tokens.easingMove
        }

        header: Item {
            // The grid starts after the margin.
            width: root.width - 2 * root.metrics.marginX
            height: Math.max(cover.y + cover.height, about.y + about.height, actions.visible ? actions.y + actions.height : 0) + (root.metrics.upright ? root.metrics.space5 : root.metrics.space6)

            Cover {
                id: cover

                y: about.y
                width: (root.metrics.upright ? 340 : 300) * root.metrics.unit
                height: 1.42 * width
                metrics: root.metrics
                address: root.view.cover ?? ""
            }

            Column {
                id: about

                anchors.left: cover.right
                anchors.leftMargin: root.metrics.upright ? root.metrics.space5 : root.metrics.space6
                anchors.right: parent.right
                y: (root.metrics.upright ? 156 : 132) * root.metrics.unit + root.above
                spacing: root.metrics.space3

                UiText {
                    width: parent.width
                    metrics: root.metrics
                    textStyle: root.metrics.upright ? UiText.Title : UiText.Display
                    text: root.view.title ?? ""
                    elide: Text.ElideRight
                    maximumLineCount: root.metrics.upright ? 3 : 2
                    wrapMode: Text.Wrap
                }

                UiText {
                    width: parent.width
                    visible: text !== ""
                    metrics: root.metrics
                    textStyle: UiText.Label
                    color: Tokens.textSecondary
                    text: [root.view.authors, root.view.genres].map(names => (names ?? []).join(", ")).filter(Boolean).join(" · ")
                    elide: Text.ElideRight
                }

                UiText {
                    width: Math.min(parent.width, 1200 * root.metrics.unit)
                    visible: text !== ""
                    metrics: root.metrics
                    textStyle: UiText.Label
                    color: Tokens.textSecondary
                    text: root.view.summary ?? ""
                    wrapMode: Text.Wrap
                    elide: Text.ElideRight
                    maximumLineCount: 4
                }

                UiText {
                    visible: root.view.lacksRoom === true
                    metrics: root.metrics
                    textStyle: UiText.Label
                    text: qsTr("Not enough space")
                }

                UiText {
                    visible: root.view.trouble !== undefined
                    metrics: root.metrics
                    text: Words.trouble(root.view.trouble ?? "", root.view.server)
                }

                Waiting {
                    metrics: root.metrics
                    expected: root.view.waiting === true
                }
            }

            ActionStack {
                id: actions

                // Under the cover in an upright window, and else beside it.
                x: root.metrics.upright ? 0 : about.x
                y: about.y + (root.metrics.upright ? Math.max(cover.height, about.height) : about.height) + root.metrics.space5
                width: parent.width - x
                visible: root.view.next !== undefined
                metrics: root.metrics
                actions: {
                    // There is one as soon as the series has a book.
                    if (root.view.next === undefined)
                        return [];
                    const read = {
                        icon: KitIcons.path("book-open"),
                        label: Words.toRead(root.view.next)
                    };
                    return root.hasCopies ? [read, root.copies()] : [read];
                }
                focusIndex: root.focused && root.atTop ? root.view.button : -1
                onChosen: index => root.reader.choose(0, index)
            }
        }

        delegate: Item {
            id: cell

            required property int index

            width: GridView.view.cellWidth
            height: GridView.view.cellHeight

            CoverCard {
                width: cell.GridView.view.cardWidth
                metrics: root.metrics
                card: root.reader.edition, root.reader.bookAt(cell.index)
                focused: root.focused && cell.index === root.focusAt
                title: Words.book(card.name)
                onChosen: root.reader.choose(1, cell.index)
                onHeld: root.reader.chooseLong(cell.index)
            }
        }
    }

    Hints {
        reader: root.reader
        metrics: root.metrics
        hints: {
            const hints = [
                {
                    button: HintBar.Back,
                    label: qsTr("Back")
                }
            ];
            if (!root.atTop)
                hints.push({
                    button: HintBar.Menu,
                    //: What can be done with a book.
                    label: qsTr("Options")
                });
            if (root.view.count > 0)
                hints.push({
                    button: HintBar.Accept,
                    label: root.atTop && root.view.button === 1 ? qsTr("Choose") : qsTr("Read")
                });
            return hints;
        }
    }
}
