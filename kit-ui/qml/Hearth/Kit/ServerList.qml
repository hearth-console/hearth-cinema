pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit

// The servers that are linked, and the button that links another. Each has a `name`,
// a `site`, the `person` who is signed in and its `standing`: "awaited", "there",
// "unreachable", "refused" or "failed".
FocusList {
    id: root

    required property WindowMetrics metrics
    required property var servers
    // The focus is not under a dialog, nor under a finger.
    required property bool focusShown

    signal chosen(int index)

    function standing(name: string): string {
        switch (name) {
        case "awaited":
            return qsTr("Connecting…");
        case "there":
            //: A server that answers.
            return qsTr("Connected");
        case "unreachable":
            //: A server that is off, or on another network.
            return qsTr("Not answering");
        case "refused":
            //: A server that does not know the one who was signed in any more.
            return qsTr("Sign in again");
        case "failed":
            //: A server that answers, but not as it should.
            return qsTr("In trouble");
        default:
            return "";
        }
    }

    entries: servers.length + 1
    spacing: metrics.space3

    delegate: Column {
        id: line

        required property int index

        // The last line links another.
        readonly property var server: root.servers[index] ?? null

        width: ListView.view.width
        spacing: root.metrics.space2

        SettingRow {
            width: parent.width
            metrics: root.metrics
            label: line.server?.name ?? qsTr("Link a server")
            value: root.standing(line.server?.standing ?? "")
            focused: root.focusShown && root.place === line.index
            onTapped: root.chosen(line.index)
        }

        UiText {
            x: root.metrics.rowPadding
            width: parent.width - 2 * x
            visible: text !== ""
            bottomPadding: root.metrics.space4
            elide: Text.ElideRight
            metrics: root.metrics
            textStyle: UiText.Label
            color: Tokens.textSecondary
            text: {
                const site = line.server?.site ?? "";
                const person = line.server?.person ?? "";
                //: %1 is an account, and %2 the address of a server.
                return person === "" ? site : qsTr("%1, at %2").arg(person).arg(site);
            }
        }
    }
}
