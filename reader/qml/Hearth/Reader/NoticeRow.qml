import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// Something for the reader to do, in place of the comics that are not there.
Item {
    id: root

    required property WindowMetrics metrics
    required property string notice
    // The one that it is about, among several.
    property string server
    required property bool focused

    signal chosen

    implicitHeight: column.height + 2 * metrics.space6

    Column {
        id: column

        x: root.metrics.marginX
        y: root.metrics.space6
        width: Math.min(root.metrics.readingWidth, root.width - 2 * x)
        spacing: root.metrics.space4

        UiText {
            width: parent.width
            wrapMode: Text.Wrap
            metrics: root.metrics
            textStyle: UiText.Title
            text: root.notice === "link" ? qsTr("Nothing to read yet") : Words.trouble(root.notice, root.server)
        }

        UiText {
            width: parent.width
            visible: text !== ""
            wrapMode: Text.Wrap
            metrics: root.metrics
            color: Tokens.textSecondary
            text: {
                switch (root.notice) {
                case "link":
                    return qsTr("Plug in a USB drive with your comics, or link your Komga, Kavita, Jellyfin or OPDS server.");
                case "unreachable":
                    return qsTr("Check that it is turned on, and on the same network.");
                default:
                    return "";
                }
            }
        }

        PillButton {
            metrics: root.metrics
            focused: root.focused
            text: {
                switch (root.notice) {
                case "link":
                    return qsTr("Link a comic server");
                case "refused":
                    return qsTr("Sign in");
                default:
                    return qsTr("Try again");
                }
            }

            Tap {
                onTapped: root.chosen()
            }
        }
    }
}
