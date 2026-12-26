pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Effects
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// The page of a film or of a series: what it is, what can be done with it, and
// the titles like it at the bottom.
Item {
    id: root

    required property Browser browser
    // As Browser.openedTitle() describes it.
    required property var title
    required property WindowMetrics metrics
    // What the hints take at the bottom of an upright window.
    required property real footHeight

    readonly property alias ready: info.ready
    // Only the page of an upright window scrolls.
    readonly property Flickable scroller: metrics.upright ? sheet : null
    readonly property bool inAlike: browser.part === Browse.Alike
    // Where the titles like it are when they have the focus.
    readonly property real alikeAt: height - 456 * metrics.unit
    // How far they have come there, from 0 to 1. The focus moves them, and not
    // what the page learns of its title.
    property real raised: inAlike && !metrics.upright ? 1 : 0

    Behavior on raised {
        Slide {}
    }

    readonly property var download: browser.edition > 0 && browser.downloadsEdition >= 0 ? browser.filmDownload() : ({})

    // Its words are too long for a round button.
    readonly property bool downloadTrouble: [Browse.NoRoom, Browse.Gone].includes(download.state)

    readonly property bool watched: browser.edition > 0 && title.id !== undefined && browser.isWatched(title.id)

    readonly property int actions: browser.edition > 0 ? browser.actionCount() : 0

    function actionAt(index: int): int {
        return browser.edition > 0 ? browser.actionAt(index) : 0;
    }

    // One or two words, but for the main one.
    function label(action: int, main: bool): string {
        switch (action) {
        case Browse.Download:
            if (download.state === Browse.Downloaded)
                return qsTr("Downloaded");
            if (downloadTrouble)
                return qsTr("Cancel");
            //: Copies a film or an episode, to watch it without the server.
            return DownloadWords.progress(download) || qsTr("Download");
        case Browse.ListEpisodes:
            return qsTr("Episodes");
        case Browse.Watched:
            if (watched)
                //: The viewer has seen this film or all of this series.
                return qsTr("Watched");
            //: Says that the viewer has seen this film or this series. Under a round button.
            return qsTr("Mark watched");
        case Browse.List:
            if (main)
                //: The list where the viewer puts what they want to watch.
                return title.listed ? qsTr("In my list") : qsTr("Add to my list");
            //: The name of the list where the viewer puts what they want to watch.
            return qsTr("My list");
        case Browse.More:
            //: Opens a menu of other things to do with a film or a series.
            return qsTr("More");
        default:
            return WatchWords.action(title);
        }
    }

    function icon(action: int): string {
        switch (action) {
        case Browse.Download:
            // The name under it tells the state, rather than what it does.
            return download.state === Browse.Downloaded ? Icons.path("check") : DownloadWords.icon(download.state);
        case Browse.ListEpisodes:
            return KitIcons.path("cards-three");
        case Browse.List:
            return Icons.path(title.listed ? "check" : "plus");
        case Browse.Watched:
            return Icons.path(watched ? "check" : "eye");
        case Browse.More:
            return KitIcons.path("dots-three");
        default:
            return Icons.path("play");
        }
    }

    // Brings what has the focus in sight. Only an upright window scrolls.
    function reveal(): void {
        if (!metrics.upright) {
            sheet.contentY = 0;
            return;
        }
        if (Touch.used)
            return;
        const end = inAlike ? sheet.contentHeight : top.y + top.height + footHeight + sheet.below;
        sheet.contentY = Math.max(0, end - sheet.height);
    }

    onInAlikeChanged: reveal()

    Connections {
        target: Touch

        function onUsedChanged() {
            root.reveal();
        }
    }

    component Slide: NumberAnimation {
        duration: Tokens.durationSlow
        easing.type: Easing.OutCubic
    }

    // The page of an upright window scrolls; the focus moves that of another.
    Flickable {
        id: sheet

        // Down to the edge of the screen.
        readonly property real below: root.metrics.upright ? SafeArea.bottom : 0

        anchors.fill: parent
        anchors.bottomMargin: -below
        contentHeight: root.metrics.upright ? alike.y + alike.height + Math.max(root.metrics.space5, root.footHeight) + below : height
        interactive: root.metrics.upright
        boundsBehavior: Flickable.DragOverBounds
        boundsMovement: Flickable.StopAtBounds
        contentItem.transform: Stretch {
            view: sheet
        }

        Glide {
            view: sheet
        }

        onContentHeightChanged: root.reveal()
        onHeightChanged: root.reveal()

        Behavior on contentY {
            enabled: !Touch.used

            Slide {}
        }

        Column {
            id: top

            // Under the picture in an upright window.
            readonly property real shownAt: root.metrics.upright ? Math.min(0.36 * root.height, 640 * root.metrics.unit) : 90 * root.metrics.unit

            x: root.metrics.marginX
            y: shownAt + root.raised * (Math.min(-110 * root.metrics.unit, root.alikeAt - height) - shownAt)
            width: Math.min(900 * root.metrics.unit, root.width - 2 * x)
            spacing: 18 * root.metrics.unit
            opacity: root.inAlike && !Touch.used ? 0.25 : 1

            Behavior on opacity {
                NumberAnimation {
                    duration: Tokens.durationBase
                }
            }

            TitleInfo {
                id: info

                width: parent.width
                title: root.title
                metrics: root.metrics
                // What it is about comes after what can be done with it.
                brief: root.metrics.upright
            }

            Row {
                visible: root.title.progress > 0
                spacing: root.metrics.iconGap

                ProgressLine {
                    anchors.verticalCenter: parent.verticalCenter
                    width: 320 * root.metrics.unit
                    height: root.metrics.space2
                    radius: height / 2
                    progress: root.title.progress ?? 0
                }

                UiText {
                    //: How much of the film is left to watch.
                    text: qsTr("%1 min left").arg(root.title.minutesLeft ?? 0)
                    color: Tokens.textSecondary
                    metrics: root.metrics
                    textStyle: UiText.Caption
                }
            }

            UiText {
                visible: root.browser.episodesRead !== Browse.Pending && !root.browser.offline && root.browser.edition > 0 && root.browser.actionAt(0) === Browse.List
                text: root.browser.episodesRead === Browse.Failed ? qsTr("The episodes can't be read right now.") : qsTr("There is no episode to watch yet.")
                color: Tokens.textSecondary
                metrics: root.metrics
                textStyle: UiText.Body
            }

            ActionStack {
                // The names of the buttons may go past the text.
                width: root.width - 2 * root.metrics.marginX
                metrics: root.metrics
                actions: Array.from({
                    length: root.actions
                }, (_, index) => {
                    const action = root.actionAt(index);
                    return {
                        icon: root.icon(action),
                        label: root.label(action, index === 0)
                    };
                })
                focusIndex: root.browser.part === Browse.Actions ? root.browser.action : -1
                onChosen: index => root.browser.touch(Browse.ActionButton, 0, index)
            }

            UiText {
                visible: root.downloadTrouble
                width: parent.width
                wrapMode: Text.Wrap
                text: DownloadWords.progress(root.download)
                color: Tokens.textSecondary
                metrics: root.metrics
                textStyle: UiText.Caption
            }

            TitleAbout {
                visible: root.metrics.upright
                width: parent.width
                title: root.title
                metrics: root.metrics
            }
        }

        Column {
            id: alike

            // A title with a lot to say pushes it down.
            y: {
                const under = top.shownAt + top.height + root.metrics.space3;
                if (root.metrics.upright)
                    return under;
                const lying = Math.max(root.height - 256 * root.metrics.unit, under);
                return lying + root.raised * (root.alikeAt - lying);
            }
            width: root.width
            // Room for the ring around a poster.
            bottomPadding: root.metrics.space3
            opacity: {
                if (cards.count === 0)
                    return 0;
                return root.inAlike || Touch.used ? 1 : 0.7;
            }
            layer.enabled: !Touch.used && !root.metrics.upright
            layer.effect: MultiEffect {
                maskEnabled: true
                maskSource: fade
                maskThresholdMin: 0.5
                maskSpreadAtMin: 1
            }

            Behavior on opacity {
                NumberAnimation {
                    duration: Tokens.durationBase
                }
            }

            RowHeading {
                width: parent.width
                text: qsTr("More like this")
                metrics: root.metrics
            }

            CardRow {
                id: cards

                width: parent.width
                height: 1.42 * cardWidth
                cardWidth: root.metrics.rowCardWidth((root.metrics.upright ? 250 : 200) * root.metrics.unit)
                metrics: root.metrics
                entries: root.browser.edition > 0 ? root.browser.alikeCount() : 0
                place: root.browser.alike

                delegate: PosterCard {
                    id: card

                    required property int index

                    width: cards.cardWidth
                    height: cards.height
                    title: root.browser.edition > 0 ? root.browser.alikeAt(index) : ({})
                    focused: root.inAlike && root.browser.alike === index
                    metrics: root.metrics

                    Tap {
                        onTapped: root.browser.touch(Browse.AlikeCard, 0, card.index)
                        onLongPressed: root.browser.hold(Browse.AlikeCard, 0, card.index)
                    }
                }
            }
        }
    }

    // The hints are over the titles like it until these have the focus, but for
    // those of an upright window.
    Rectangle {
        id: fade

        width: root.width
        height: alike.height
        visible: false
        layer.enabled: true
        gradient: Gradient {
            orientation: Gradient.Horizontal

            GradientStop {
                position: 0.55
                color: "white"
            }
            GradientStop {
                position: 0.72
                color: Qt.rgba(1, 1, 1, root.inAlike ? 1 : 0)

                Behavior on color {
                    ColorAnimation {
                        duration: Tokens.durationBase
                    }
                }
            }
        }
    }
}
