import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// Says for a moment what was just done, where nothing else shows it.
Rectangle {
    id: root

    required property Music music
    required property WindowMetrics metrics

    property string text

    // It hides what plays, which has the same place.
    width: metrics.upright ? parent.width : 514 * metrics.unit
    height: (metrics.upright ? 104 : 80) * metrics.unit
    radius: metrics.radiusMedium
    color: Tokens.bgElevated
    visible: opacity > 0
    opacity: stay.running ? 1 : 0

    CrossFade on opacity {}

    Timer {
        id: stay

        interval: 3000
    }

    Connections {
        target: root.music

        function onNoticed(notice) {
            switch (notice) {
            case Playing.Queued:
                root.text = qsTr("Added to the queue");
                break;
            case Playing.Listed:
                root.text = qsTr("Added to my list");
                break;
            case Playing.Unlisted:
                root.text = qsTr("Removed from my list");
                break;
            case Playing.DownloadStarted:
                root.text = qsTr("Download started");
                break;
            default:
                root.text = qsTr("Download cancelled");
            }
            stay.restart();
        }
    }

    Icon {
        id: mark

        x: root.metrics.space4
        anchors.verticalCenter: parent.verticalCenter
        name: "check"
        size: root.metrics.iconRow
        color: Tokens.textPrimary
    }

    UiText {
        id: label

        anchors.left: mark.right
        anchors.leftMargin: root.metrics.iconGap
        anchors.verticalCenter: parent.verticalCenter
        metrics: root.metrics
        textStyle: UiText.Label
        text: root.text
    }
}
