import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// Asks for what the listener's server needs.
Item {
    id: root

    required property Music music
    required property WindowMetrics metrics

    readonly property bool leads: true

    readonly property var view: music.asking

    function title(): string {
        switch (view.question) {
        case "address":
            return qsTr("What is the address of your server?");
        case "name":
            return qsTr("What is the name of your account?");
        case "password":
            return qsTr("What is the password?");
        default:
            return "";
        }
    }

    function help(): string {
        switch (view.question) {
        case "address":
            return qsTr("Navidrome, Jellyfin or another music server, such as 192.168.1.5 or music.example.org");
        case "name":
            //: %1 is the kind of the server: "Navidrome".
            return qsTr("The one you use on %1.").arg(view.server);
        default:
            return "";
        }
    }

    function trouble(): string {
        switch (view.trouble) {
        case undefined:
            return "";
        case "unreachable":
            return qsTr("Nothing answers at this address.");
        case "refused":
            return qsTr("The name or the password is wrong.");
        default:
            return Words.trouble(view.trouble);
        }
    }

    TypingView {
        id: typing

        anchors.fill: parent
        metrics: root.metrics
        entry: root.music.textEntry
        buttonLabels: root.music.buttonLabels
        title: root.title()
        trouble: root.trouble()
        help: root.help()
        pending: qsTr("Connecting…")
        waiting: root.view.waiting === true
        hints: root.view.question === "address" ? Qt.ImhUrlCharactersOnly : Qt.ImhNone
        onRetyped: text => root.music.retype(text)
        onAccepted: root.music.acceptTyping()
        onCancelled: root.music.cancelTyping()
        onCaretRequested: position => root.music.placeCaret(position)
        onKeyTouched: (finger, phase, x, y) => root.music.touchKeyboard(finger, phase, x, y)
    }

    Hints {
        music: root.music
        metrics: root.metrics
        hints: [
            // The accents of a letter close first.
            hint(HintBar.Back, root.music.textEntry.variants.length > 0 ? qsTr("Back") : qsTr("Cancel"))]
    }

    Connections {
        target: root.music

        function onNudged(direction) {
            typing.nudge(direction);
        }
    }
}
