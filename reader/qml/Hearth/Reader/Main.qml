import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// The page that is open, and what stands over it.
Item {
    id: root

    required property Reader reader

    // Of what the bars of the system leave.
    readonly property real roomX: width - SafeArea.left - SafeArea.right
    readonly property real roomY: height - SafeArea.top - SafeArea.bottom
    readonly property WindowMetrics metrics: WindowMetrics {
        viewWidth: root.roomX
        viewHeight: root.roomY
    }
    readonly property bool covered: reader.over !== Reading.NothingOver || reader.opening || Updates.open

    // The keys stand for the buttons of a controller.
    function button(key: int): int {
        switch (key) {
        case Qt.Key_Up:
            return Reading.Up;
        case Qt.Key_Down:
            return Reading.Down;
        case Qt.Key_Left:
            return Reading.Left;
        case Qt.Key_Right:
            return Reading.Right;
        case Qt.Key_Return:
            return Reading.Confirm;
        case Qt.Key_Escape:
            return Reading.Back;
        case Qt.Key_Tab:
            return Reading.Menu;
        case Qt.Key_Space:
            return Reading.Action;
        case Qt.Key_PageUp:
            return Reading.Previous;
        case Qt.Key_PageDown:
            return Reading.Next;
        case Qt.Key_Minus:
            return Reading.Smaller;
        case Qt.Key_Plus:
        case Qt.Key_Equal:
            return Reading.Larger;
        default:
            return -1;
        }
    }

    function resize() {
        if (roomX > 0 && roomY > 0)
            reader.resize(roomX, roomY, Screen.devicePixelRatio);
    }

    // Both sides change when the window is turned: no page is made for one of them.
    onRoomXChanged: Qt.callLater(resize)
    onRoomYChanged: Qt.callLater(resize)

    focus: true
    Keys.onPressed: event => {
        if (Updates.open) {
            if (!event.isAutoRepeat)
                Updates.press(event.key);
            return;
        }
        if (reader.typing) {
            if (!event.isAutoRepeat)
                reader.typeKey(event.key, event.text, true);
            return;
        }
        const pressed = button(event.key);
        if (pressed >= 0 && !event.isAutoRepeat)
            reader.press(pressed);
    }
    Keys.onReleased: event => {
        if (!event.isAutoRepeat)
            reader.typeKey(event.key, event.text, false);
        const released = button(event.key);
        if (released >= 0 && !event.isAutoRepeat)
            reader.release(released);
    }

    Window.onActiveChanged: {
        if (!Window.active)
            reader.letKeysGo();
    }

    Connections {
        target: root.reader

        function onConfirmed() {
            Motion.pressed();
        }

        function onNudged(direction) {
            if (root.reader.over === Reading.NothingOver && !root.reader.typing)
                push.play(direction);
        }
    }

    FrameAnimation {
        running: root.reader.ticking
        onTriggered: root.reader.tick()
    }

    Item {
        anchors.fill: parent
        enabled: root.reader.over === Reading.NothingOver && !Updates.open
        transform: Nudge {
            id: push

            metrics: root.metrics
        }

        Pages {
            anchors.fill: parent
            anchors.leftMargin: SafeArea.left
            anchors.topMargin: SafeArea.top
            anchors.rightMargin: SafeArea.right
            anchors.bottomMargin: SafeArea.bottom
            reader: root.reader
            metrics: root.metrics
            covered: root.covered
        }
    }

    // A book that takes a while to open.
    Rectangle {
        anchors.fill: parent
        visible: opening.visible
        color: Tokens.scrim
    }

    Waiting {
        id: opening

        anchors.centerIn: parent
        metrics: root.metrics
        expected: root.reader.opening
    }

    component Question: QuestionDialog {
        id: question

        required property int about

        metrics: root.metrics
        buttonLabels: root.reader.buttonLabels
        confirmsRight: root.reader.confirmsRight
        shown: root.reader.over === about
        focusIndex: root.reader.overFocus
        onTapped: answer => root.reader.choose(0, answer)

        Connections {
            target: root.reader
            enabled: question.shown

            function onNudged(direction) {
                question.nudge(direction);
            }
        }
    }

    // What is kept here of a server goes away.
    component ServerLeft: Question {
        // Kept while the dialog fades out.
        property var server: ({})

        onShownChanged: if (shown)
            server = root.reader.servers.chosen
        details: {
            if (server.isToldPlaces)
                return qsTr("Your comics stay on the server, and your place in each of them too. The downloads are removed.");
            return qsTr("Your comics stay on the server. Your place in each of them and the downloads are removed.");
        }
    }

    component Removal: Question {
        details: qsTr("To read away from home, download again.")
        answers: [
            qsTr("Cancel"),
            //: Removes the download.
            qsTr("Remove")]
    }

    Item {
        anchors.fill: parent
        anchors.leftMargin: SafeArea.left
        anchors.topMargin: SafeArea.top
        anchors.rightMargin: SafeArea.right
        anchors.bottomMargin: SafeArea.bottom

        Question {
            about: Reading.Quitting
            title: qsTr("Quit Hearth Reader?")
            details: qsTr("Your place in each book is kept.")
            answers: [qsTr("Cancel"), qsTr("Quit")]
        }

        Question {
            about: Reading.AskingForDrives
            title: qsTr("Show the books of this USB drive?")
            details: qsTr("Then allow Hearth Reader to access files, in the settings that open.")
            answers: [qsTr("Not now"),
                //: Lets the application read the drive.
                qsTr("Allow")]
        }

        Question {
            // Kept while the dialog fades out.
            property var server: ({})

            about: Reading.OfServer
            onShownChanged: if (shown)
                server = root.reader.servers.chosen
            stacked: true
            title: server.name ?? ""
            details: server.site ?? ""
            answers: [qsTr("Close"),
                //: Gives a server another name.
                qsTr("Rename"), server.standing === "refused" ? qsTr("Sign in again") : qsTr("Change account"), qsTr("Sign out")]
        }

        ServerLeft {
            about: Reading.SigningOut
            //: %1 is the name of a server.
            title: qsTr("Sign out of “%1”?").arg(server.name ?? "")
            answers: [qsTr("Cancel"), qsTr("Sign out")]
        }

        ServerLeft {
            about: Reading.Replacing
            //: %1 is the name of a server.
            title: qsTr("Change the account of “%1”?").arg(server.name ?? "")
            answers: [qsTr("Cancel"), qsTr("Change account")]
        }

        Question {
            readonly property var book: root.reader.edition, root.reader.bookAt(root.reader.series.focus)

            about: Reading.OfBook
            stacked: true
            title: Words.shortly(book.name)
            details: ""
            answers: {
                const mark = book.finished ? qsTr("Mark as unread") : qsTr("Mark as read");
                if (root.reader.series.copies === undefined)
                    return [qsTr("Close"), mark];
                switch (book.copy) {
                case undefined:
                    return [qsTr("Close"), mark,
                        //: Copies a book from its server.
                        qsTr("Download")];
                case "whole":
                    return [qsTr("Close"), mark, qsTr("Remove the download")];
                case "failed":
                    return [qsTr("Close"), mark, qsTr("Cancel the download"),
                        //: After the download of a book failed.
                        qsTr("Try again")];
                default:
                    return [qsTr("Close"), mark, qsTr("Cancel the download")];
                }
            }
        }

        Removal {
            about: Reading.RemovingSeries
            title: qsTr("Remove the download of %n book(s)?", "", root.reader.series.whole ?? 0)
        }

        Removal {
            readonly property var book: root.reader.edition, root.reader.bookAt(root.reader.series.focus)

            about: Reading.RemovingBook
            //: %1 is a book: "Volume 3".
            title: qsTr("Remove the download of “%1”?").arg(Words.shortly(book.name))
        }

        Question {
            id: choosingPlace

            // Kept while the dialog fades out.
            property var places: ({})

            about: Reading.ChoosingPlace
            onShownChanged: if (shown)
                places = root.reader.places
            stacked: true
            title: qsTr("Where do you want to resume?")
            details: qsTr("You have read this on another device too.")
            answers: [qsTr("Cancel"),
                //: %1 is a place in a book: "Page 12".
                qsTr("%1, on this device").arg(Words.leftAt(places.here)),
                //: %1 is a place in a book: "Page 12".
                qsTr("%1, on another device").arg(Words.leftAt(places.elsewhere))]
        }

        Question {
            about: Reading.Damaged
            title: qsTr("This book is damaged")
            details: qsTr("Its pages cannot be read.")
            answers: [qsTr("Close")]
        }

        Question {
            about: Reading.Unsupported
            title: qsTr("This book cannot be opened")
            details: qsTr("Its file is protected, or of a kind that is not supported.")
            answers: [qsTr("Close")]
        }

        Question {
            about: Reading.Refused
            title: qsTr("This book cannot be opened")
            details: qsTr("The server doesn't let your account read it. Ask the person who runs the server, or sign in again in the settings.")
            answers: [qsTr("Close")]
        }

        Question {
            about: Reading.Unreachable
            title: qsTr("The comic server isn't answering.")
            details: qsTr("Check that it is turned on, and on the same network.")
            answers: [qsTr("Close")]
        }

        Question {
            about: Reading.Failed
            title: qsTr("This book cannot be opened")
            details: qsTr("Try again in a moment.")
            answers: [qsTr("Close")]
        }

        UpdatesDialog {
            application: "Hearth Reader"
            metrics: root.metrics
            buttonLabels: root.reader.buttonLabels
            confirmsRight: root.reader.confirmsRight
        }

        UpdateNotice {
            anchors.right: parent.right
            anchors.rightMargin: root.metrics.marginX
            y: 146 * root.metrics.unit
            atHome: root.reader.root === Reading.Home && root.reader.above === "" && !root.covered
            metrics: root.metrics
        }
    }
}
