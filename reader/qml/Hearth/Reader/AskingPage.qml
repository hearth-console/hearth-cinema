import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// Asks for what the reader looks for, or what a server needs.
Item {
    id: root

    required property Reader reader
    required property WindowMetrics metrics
    required property bool covered

    readonly property var view: reader.asking
    readonly property bool leads: true

    function title(): string {
        switch (view.question) {
        case "address":
            return qsTr("What is the address of your server?");
        case "name":
            return qsTr("What is the name of your account?");
        case "password":
            return qsTr("What is the password?");
        case "search":
            return qsTr("Search for a series");
        case "server-name":
            return qsTr("What do you want to call this server?");
        default:
            return "";
        }
    }

    function help(): string {
        switch (view.question) {
        case "address":
            return qsTr("Komga, Kavita, Jellyfin or an OPDS catalogue, such as 192.168.1.5 or comics.example.org");
        case "name":
            if (view.byMail)
                //: %1 is the kind of the server: "Komga".
                return qsTr("On %1, it is an email address.").arg(view.server);
            //: %1 is the kind of the server: "Kavita".
            return qsTr("The one you use on %1.").arg(view.server ?? "");
        default:
            return "";
        }
    }

    function trouble(): string {
        switch (view.trouble) {
        case "unreachable":
            return qsTr("Nothing answers at this address.");
        case "untrusted":
            return qsTr("The certificate of this server cannot be trusted.");
        case "no-server":
            return qsTr("There is no server of comics or novels at this address.");
        case "too-old":
            return qsTr("This server is too old. Its owner can update it.");
        case "refused":
            return qsTr("The name or the password is wrong.");
        case "failed":
            return qsTr("Something went wrong on the server. Try again.");
        default:
            return "";
        }
    }

    TypingView {
        id: typing

        anchors.fill: parent
        metrics: root.metrics
        entry: root.reader.textEntry
        buttonLabels: root.reader.buttonLabels
        title: root.title()
        trouble: root.trouble()
        help: root.help()
        pending: qsTr("Connecting…")
        waiting: root.view.waiting === true
        covered: root.covered
        hints: root.view.question === "address" ? Qt.ImhUrlCharactersOnly : root.view.byMail === true && root.view.question === "name" ? Qt.ImhEmailCharactersOnly : Qt.ImhNone
        enterKey: root.view.question === "search" ? Qt.EnterKeySearch : Qt.EnterKeyDone
        onRetyped: text => root.reader.retype(text)
        onAccepted: root.reader.acceptTyping()
        onCancelled: root.reader.cancelTyping()
        onCaretRequested: position => root.reader.placeCaret(position)
        onKeyTouched: (finger, phase, x, y) => root.reader.touchKeyboard(finger, phase, x, y)
    }

    Hints {
        reader: root.reader
        metrics: root.metrics
        hints: [
            {
                button: HintBar.Back,
                label: root.reader.textEntry.variants.length > 0 ? qsTr("Back") : qsTr("Cancel")
            }
        ]
    }

    Connections {
        target: root.reader

        function onNudged(direction) {
            typing.nudge(direction);
        }
    }
}
