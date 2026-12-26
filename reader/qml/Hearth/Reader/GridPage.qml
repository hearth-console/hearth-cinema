import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// All the series of a library, or those that a search found.
Item {
    id: root

    required property Reader reader
    required property WindowMetrics metrics
    required property bool focused
    // As Reader has the grids.
    required property var view
    // A page of the menu, whose entry says what it is, and which takes this at the
    // bottom.
    property bool ofMenu: false
    property real footHeight: 0

    // Which grid it is, and what has the focus: the cards follow these alone.
    readonly property int place: view.place ?? 0
    readonly property int focusAt: view.focus ?? 0
    readonly property bool ready: view.count > 0 || !view.waiting
    readonly property Flickable scroller: covers
    readonly property string name: {
        if (view.search !== undefined)
            //: The title of what a search found. %1 is what was typed.
            return qsTr("“%1”").arg(view.search);
        return view.category ?? Words.onDrives();
    }

    Waiting {
        anchors.centerIn: parent
        metrics: root.metrics
        expected: root.view.waiting === true && root.view.count === 0
    }

    UiText {
        anchors.centerIn: parent
        width: Math.min(root.metrics.readingWidth, parent.width - 2 * root.metrics.marginX)
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        visible: !root.view.waiting && root.view.count === 0
        metrics: root.metrics
        color: Tokens.textSecondary
        text: {
            if (root.view.trouble !== undefined)
                return Words.trouble(root.view.trouble, root.view.server);
            if (root.view.search !== undefined)
                return qsTr("Nothing matches.");
            return qsTr("There is nothing to read here yet.");
        }
    }

    Connections {
        target: root.reader
        enabled: root.ofMenu

        function onReturned() {
            covers.rise();
        }
    }

    CoverGrid {
        id: covers

        anchors.fill: parent
        // Under the menu, where there is no title.
        anchors.topMargin: root.ofMenu ? 130 * root.metrics.unit : root.metrics.contentTop
        anchors.bottomMargin: root.footHeight > 0 ? root.footHeight : -SafeArea.bottom
        reader: root.reader
        metrics: root.metrics
        entries: root.view.count
        place: root.focusAt
        leftAt: root.view.leftAt ?? NaN

        delegate: Item {
            id: cell

            required property int index

            width: GridView.view.cellWidth
            height: GridView.view.cellHeight

            CoverCard {
                width: cell.GridView.view.cardWidth
                metrics: root.metrics
                card: root.reader.edition, root.reader.gridCardAt(root.place, cell.index)
                focused: root.focused && !Touch.used && cell.index === root.focusAt
                title: card.title ?? ""
                subtitle: card.server ?? ""
                onChosen: {
                    root.reader.leaveAt(cell.y - covers.contentY);
                    root.reader.choose(0, cell.index);
                }
            }
        }
    }

    Hints {
        visible: !root.ofMenu && (!Touch.used || note !== "")
        reader: root.reader
        metrics: root.metrics
        note: root.view.count > 0 ? Words.trouble(root.view.trouble ?? "", root.view.server) : ""
        hints: {
            const back = {
                button: HintBar.Back,
                label: qsTr("Back")
            };
            const open = {
                button: HintBar.Accept,
                label: qsTr("Open")
            };
            return root.view.count > 0 ? [back, open] : [back];
        }
    }
}
