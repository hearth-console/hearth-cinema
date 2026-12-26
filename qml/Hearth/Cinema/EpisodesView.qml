pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Effects
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// The seasons of a series on the left, and the episodes of one on the right.
Item {
    id: root

    required property Browser browser
    // As Browser.openedTitle() describes it.
    required property var title
    required property WindowMetrics metrics

    readonly property alias ready: name.ready
    readonly property int seasons: browser.edition > 0 ? browser.seasonCount() : 0
    readonly property bool inSeasons: browser.part === Browse.Seasons

    component Label: UiText {
        elide: Text.ElideRight
        color: Tokens.textSecondary
        metrics: root.metrics
        textStyle: UiText.Caption
    }

    Column {
        id: left

        x: root.metrics.marginX
        // Under the way back in an upright window.
        y: (root.metrics.upright ? 146 : 90) * root.metrics.unit
        width: root.metrics.upright ? root.width - 2 * x : 520 * root.metrics.unit
        spacing: root.metrics.space3

        TitleName {
            id: name

            width: parent.width
            title: root.title
            logoWidth: 460 * root.metrics.unit
            logoHeight: 170 * root.metrics.unit
            metrics: root.metrics
        }

        Label {
            width: parent.width
            text: [root.title.year, root.title.seasons && qsTr("%n season(s)", "", root.title.seasons)].filter(Boolean).join(" · ")
        }
    }

    FocusList {
        id: seasonList

        anchors.left: parent.left
        anchors.leftMargin: root.metrics.upright ? 0 : root.metrics.marginX - root.metrics.rowPadding
        anchors.top: left.bottom
        anchors.topMargin: (root.metrics.upright ? 24 : 56) * root.metrics.unit
        // Side by side over the episodes of an upright window.
        orientation: root.metrics.upright ? ListView.Horizontal : ListView.Vertical
        leftMargin: root.metrics.upright ? root.metrics.marginX : 0
        rightMargin: leftMargin
        width: root.metrics.upright ? root.width : 520 * root.metrics.unit + root.metrics.rowPadding
        height: root.metrics.upright ? 88 * root.metrics.unit : root.height - y - 120 * root.metrics.unit
        clip: true
        entries: root.seasons
        place: root.browser.season
        preferredHighlightBegin: 72 * root.metrics.unit
        preferredHighlightEnd: (root.metrics.upright ? width : height) - 72 * root.metrics.unit

        delegate: ActionPill {
            required property int index

            readonly property var season: root.browser.edition > 0 ? root.browser.seasonAt(index) : ({})

            width: root.metrics.upright ? implicitWidth : seasonList.width
            metrics: root.metrics
            label: WatchWords.season(season.number)
            value: root.metrics.upright ? "" : qsTr("%n episode(s)", "", season.count ?? 0)
            focused: root.inSeasons && current
            current: root.browser.season === index
            onTapped: root.browser.touch(Browse.SeasonEntry, 0, index)

            Tap {
                onLongPressed: root.browser.hold(Browse.SeasonEntry, 0, index)
            }
        }
    }

    // Each season has a list of its own.
    Passage {
        id: episodes

        // Around a picture.
        readonly property real ringRoom: 20 * root.metrics.unit

        anchors.fill: parent
        anchors.leftMargin: (root.metrics.upright ? root.metrics.marginX : 684 * root.metrics.unit) - ringRoom
        anchors.topMargin: root.metrics.upright ? seasonList.y + seasonList.height - 60 * root.metrics.unit : 0
        showing: root.seasons > 0 ? String(root.browser.season) : ""
        opacity: root.inSeasons && !Touch.used ? 0.6 : 1

        Behavior on opacity {
            NumberAnimation {
                duration: Tokens.durationBase
            }
        }

        Scene {
            id: scene

            readonly property int place: Number(showing)
            readonly property var season: root.browser.edition > 0 ? root.browser.seasonAt(place) : ({})

            ActionPill {
                id: seasonDownload

                readonly property var state: (root.browser.edition > 0 && root.browser.downloadsEdition >= 0 ? root.browser.seasonDownload(scene.place) : ({})).state

                anchors.right: parent.right
                anchors.rightMargin: root.metrics.marginX
                anchors.verticalCenter: heading.verticalCenter
                visible: scene.season.downloadable === true
                icon: DownloadWords.icon(state)
                label: {
                    if (state === undefined)
                        return qsTr("Download the season");
                    //: Of the episodes of a season.
                    return state === Browse.Downloaded ? qsTr("Remove the season") : qsTr("Cancel the downloads");
                }
                focused: !root.inSeasons && root.browser.aim === Browse.SeasonDownload
                current: true
                metrics: root.metrics
                onTapped: root.browser.touch(Browse.DownloadOfSeason, scene.place, 0)
            }

            Label {
                id: heading

                x: episodes.ringRoom
                y: 90 * root.metrics.unit
                width: seasonDownload.x - x - root.metrics.space3
                text: WatchWords.season(scene.season.number)
                color: Tokens.textPrimary
                textStyle: UiText.Heading
            }

            Item {
                id: masked

                anchors.fill: parent
                anchors.topMargin: seasonDownload.y + seasonDownload.height
                layer.enabled: true
                layer.effect: MultiEffect {
                    maskEnabled: true
                    maskSource: fade
                    maskThresholdMin: 0.5
                    maskSpreadAtMin: 1
                }

                FocusList {
                    id: list

                    anchors.fill: parent
                    anchors.leftMargin: episodes.ringRoom
                    topMargin: episodes.ringRoom
                    entries: scene.season.count ?? 0
                    place: root.browser.episode
                    // The episode before stays in sight, and the last ones are
                    // not in the fade.
                    preferredHighlightBegin: 270 * root.metrics.unit
                    preferredHighlightEnd: 520 * root.metrics.unit
                    footer: Item {
                        width: 1
                        height: 170 * root.metrics.unit
                    }

                    delegate: EpisodeRow {
                        required property int index

                        readonly property bool hasFocus: !root.inSeasons && root.browser.episode === index

                        width: list.width - root.metrics.marginX
                        height: implicitHeight
                        episode: root.browser.edition > 0 ? root.browser.episodeAt(scene.place, index) : ({})
                        download: root.browser.edition > 0 && root.browser.downloadsEdition >= 0 ? root.browser.episodeDownload(scene.place, index) : ({})
                        focused: hasFocus && root.browser.aim === Browse.Episode
                        aimsAtDownload: hasFocus && root.browser.aim === Browse.EpisodeDownload
                        metrics: root.metrics
                        onChosen: root.browser.touch(Browse.EpisodeCard, scene.place, index)
                        onHeld: root.browser.hold(Browse.EpisodeCard, scene.place, index)
                        onDownloadChosen: root.browser.touch(Browse.DownloadOfEpisode, scene.place, index)
                    }
                }
            }

            Rectangle {
                id: fade

                width: masked.width
                height: masked.height
                visible: false
                layer.enabled: true
                gradient: Gradient {
                    // What has gone by, and not the first one where it starts.
                    GradientStop {
                        position: 0
                        color: Qt.alpha("white", 1 - Math.min(1, Math.max(0, list.contentY - list.originY + list.topMargin) / episodes.ringRoom))
                    }
                    GradientStop {
                        position: 2 * episodes.ringRoom / fade.height
                        color: "white"
                    }
                    GradientStop {
                        position: 1 - 190 * root.metrics.unit / fade.height
                        color: "white"
                    }
                    GradientStop {
                        position: 1 - 20 * root.metrics.unit / fade.height
                        color: "transparent"
                    }
                }
            }
        }
    }
}
