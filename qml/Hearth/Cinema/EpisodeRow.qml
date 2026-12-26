import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// An episode of a list: its picture, and what it is about.
Item {
    id: root

    // As Browser.episodeAt() describes it.
    required property var episode
    // As Browser.episodeDownload() describes it.
    required property var download
    required property bool focused
    // The focus is on the download instead.
    required property bool aimsAtDownload
    required property WindowMetrics metrics

    signal chosen
    signal downloadChosen

    // How high the picture is, and then what goes under it.
    implicitHeight: metrics.upright ? card.height + (synopsis.visible ? synopsis.height + metrics.space3 : 0) + metrics.space6 : 250 * metrics.unit

    Tap {
        onTapped: root.chosen()
    }

    component Label: UiText {
        width: parent.width
        elide: Text.ElideRight
        color: Tokens.textSecondary
        metrics: root.metrics
        textStyle: UiText.Caption
    }

    EpisodePicture {
        id: card

        width: (root.metrics.upright ? 288 : 392) * root.metrics.unit
        height: (root.metrics.upright ? 162 : 220) * root.metrics.unit
        episode: root.episode
        focused: root.focused
        metrics: root.metrics
    }

    Column {
        anchors.left: card.right
        anchors.leftMargin: 36 * root.metrics.unit
        anchors.right: button.left
        anchors.rightMargin: root.metrics.upright ? root.metrics.space2 : anchors.leftMargin
        anchors.verticalCenter: card.verticalCenter
        spacing: 6 * root.metrics.unit

        Label {
            text: card.name
            color: Tokens.textPrimary
            wrapMode: Text.WordWrap
            maximumLineCount: root.metrics.upright ? 2 : 1
            textStyle: UiText.Body
        }

        Label {
            visible: text !== "" && !root.metrics.upright
            text: root.episode.synopsis ?? ""
            wrapMode: Text.WordWrap
            maximumLineCount: 3
            textStyle: UiText.Label
        }

        Row {
            width: parent.width
            spacing: root.metrics.space2

            Label {
                width: implicitWidth
                visible: text !== ""
                //: How long an episode lasts, in minutes.
                text: root.episode.minutes === undefined ? "" : qsTr("%1 min").arg(root.episode.minutes)
            }

            Label {
                width: implicitWidth
                visible: root.episode.watched === true && root.episode.minutes !== undefined
                text: "·"
            }

            Icon {
                anchors.verticalCenter: parent.verticalCenter
                visible: root.episode.watched === true
                name: "check"
                size: root.metrics.captionSize
                color: Tokens.textSecondary
            }

            Label {
                width: implicitWidth
                visible: root.episode.watched === true
                //: The viewer has seen this episode to its end.
                text: qsTr("Watched")
            }

            Label {
                width: implicitWidth
                visible: status.text !== "" && root.episode.minutes !== undefined
                text: "·"
            }

            Label {
                id: status

                width: Math.min(implicitWidth, parent.width - x)
                visible: text !== ""
                text: {
                    const progress = DownloadWords.progress(root.download);
                    switch (root.download.state) {
                    case Browse.Downloaded:
                        //: Said of an episode, with its size on the disk.
                        return qsTr("Downloaded, %1").arg(progress);
                    case Browse.Copying:
                        //: Said of an episode, with how far it is.
                        return qsTr("Download: %1").arg(progress);
                    default:
                        return progress;
                    }
                }
            }
        }
    }

    // There is no room beside the picture of an upright window.
    Label {
        id: synopsis

        anchors.top: card.bottom
        anchors.topMargin: root.metrics.space3
        visible: root.metrics.upright && text !== ""
        text: root.episode.synopsis ?? ""
        wrapMode: Text.WordWrap
        maximumLineCount: 3
        textStyle: UiText.Label
    }

    DownloadButton {
        id: button

        anchors.right: parent.right
        anchors.verticalCenter: card.verticalCenter
        visible: root.episode.downloadable === true
        download: root.download
        focused: root.aimsAtDownload && !Touch.used
        metrics: root.metrics

        Tap {
            gesturePolicy: TapHandler.WithinBounds
            onTapped: root.downloadChosen()
        }
    }
}
