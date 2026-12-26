pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// What there is to play, the song that plays, and what stands over them.
Item {
    id: root

    required property Music music

    readonly property WindowMetrics metrics: WindowMetrics {
        // Of what the bars of the system leave.
        viewWidth: root.width - SafeArea.left - SafeArea.right
        viewHeight: root.height - SafeArea.top - SafeArea.bottom
    }
    readonly property bool upright: metrics.upright
    readonly property var browse: music.browse
    // Something stands over the pages.
    readonly property bool covered: music.question !== Playing.Nothing || options.shown || Updates.open

    // The keys stand for the buttons of a controller.
    function button(key: int): int {
        switch (key) {
        case Qt.Key_Up:
            return Playing.Up;
        case Qt.Key_Down:
            return Playing.Down;
        case Qt.Key_Left:
            return Playing.Left;
        case Qt.Key_Right:
            return Playing.Right;
        case Qt.Key_Return:
            return Playing.Confirm;
        case Qt.Key_Escape:
            return Playing.Back;
        case Qt.Key_Space:
            return Playing.Action;
        case Qt.Key_Tab:
            return Playing.Menu;
        default:
            return -1;
        }
    }

    onUprightChanged: music.setUpright(upright)
    Component.onCompleted: music.setUpright(upright)

    focus: true
    Keys.onPressed: event => {
        if (Updates.open) {
            if (!event.isAutoRepeat)
                Updates.press(event.key);
            return;
        }
        if (music.typing) {
            if (!event.isAutoRepeat)
                music.typeKey(event.key, event.text, true);
            return;
        }
        const pressed = button(event.key);
        if (pressed >= 0 && !event.isAutoRepeat)
            music.press(pressed);
    }
    Keys.onReleased: event => {
        if (music.typing && !event.isAutoRepeat)
            music.typeKey(event.key, event.text, false);
        const released = button(event.key);
        if (released >= 0 && !event.isAutoRepeat)
            music.release(released);
    }

    Window.onActiveChanged: {
        if (!Window.active)
            music.letKeysGo();
    }

    Connections {
        target: root.music

        function onConfirmed() {
            Motion.pressed();
        }

        function onNudged(direction) {
            if (!root.music.typing && !root.covered)
                push.play(direction);
        }
    }

    FrameAnimation {
        running: root.music.ticking
        onTriggered: root.music.tick()
    }

    Item {
        anchors.fill: parent
        enabled: !root.covered
        transform: Nudge {
            id: push

            metrics: root.metrics
        }

        // What there is to play, and the song that plays or a question of the server
        // over all of it.
        Navigation {
            anchors.fill: parent
            anchors.leftMargin: SafeArea.left
            anchors.topMargin: SafeArea.top
            anchors.rightMargin: SafeArea.right
            anchors.bottomMargin: SafeArea.bottom
            metrics: root.metrics
            above: root.music.typing ? "asking" : root.music.onPlayer ? "player" : ""
            kinds: ({
                    asking: asking,
                    player: player
                })
            onBackChosen: root.music.goBack()

            Pages {
                id: pages

                anchors.fill: parent
                music: root.music
                metrics: root.metrics
                barHeight: bar.wanted ? bar.height + root.metrics.space3 : 0
            }

            // The pages leave under it, down to the menu of an upright window or to the
            // edge, and the hints are read over it.
            Rectangle {
                readonly property real under: pages.menuHeight > 0 ? 0 : SafeArea.bottom

                anchors.bottom: parent.bottom
                anchors.bottomMargin: pages.menuHeight - under
                x: -SafeArea.left
                width: parent.width + SafeArea.left + SafeArea.right
                height: (root.upright ? pages.footOver(0) : 140 * root.metrics.unit) + under
                // A finger sees what goes by up to the edge of an upright window.
                visible: !(root.upright && Touch.used)
                gradient: Gradient {
                    GradientStop {
                        position: 0
                        color: Qt.alpha(Tokens.bgBase, 0)
                    }
                    GradientStop {
                        position: 0.3
                        color: Tokens.bgBase
                    }
                }
            }

            // At the bottom, over the menu of an upright window.
            Item {
                id: foot

                x: root.metrics.marginX
                width: parent.width - 2 * x
                anchors.top: parent.top
                anchors.bottom: parent.bottom
                anchors.bottomMargin: pages.menuHeight + (root.upright ? root.metrics.space3 : root.metrics.space4)

                Behavior on anchors.bottomMargin {
                    NumberAnimation {
                        duration: Tokens.durationSlow
                        easing.type: Tokens.easingMove
                    }
                }

                PlayingBar {
                    id: bar

                    readonly property bool wanted: root.music.song.title !== undefined

                    anchors.bottom: parent.bottom
                    // Not as it leaves.
                    enabled: wanted
                    music: root.music
                    metrics: root.metrics
                    visible: opacity > 0
                    // The hints of a question are there in an upright window.
                    opacity: wanted && !(root.upright && (root.music.question !== Playing.Nothing || Updates.open)) ? 1 : 0

                    CrossFade on opacity {}
                }

                Notice {
                    anchors.bottom: parent.bottom
                    music: root.music
                    metrics: root.metrics
                }
            }

            BrowseHints {
                anchors.bottomMargin: root.metrics.marginBottom + (root.upright ? pages.menuHeight + pages.barHeight : 0)
                music: root.music
                metrics: root.metrics
            }
        }
    }

    Component {
        id: asking

        AskingPage {
            music: root.music
            metrics: root.metrics
        }
    }

    Component {
        id: player

        PlayerPage {
            music: root.music
            metrics: root.metrics
        }
    }

    // Off the bars of the system.
    component Inset: Item {
        anchors.fill: parent
        anchors.leftMargin: SafeArea.left
        anchors.topMargin: SafeArea.top
        anchors.rightMargin: SafeArea.right
        anchors.bottomMargin: SafeArea.bottom
    }

    OptionsPanel {
        id: options

        anchors.fill: parent
        music: root.music
        metrics: root.metrics
    }

    component Question: QuestionDialog {
        id: question

        // A Playing.Question.
        required property int about

        metrics: root.metrics
        buttonLabels: root.music.buttonLabels
        confirmsRight: root.music.confirmsRight
        shown: root.music.question === about
        focusIndex: root.music.questionFocus
        onTapped: answer => root.music.touch(Touching.Answer, answer, 0)

        Connections {
            target: root.music
            enabled: question.shown

            function onNudged(direction) {
                question.nudge(direction);
            }
        }
    }

    Inset {
        Question {
            about: Playing.Quitting
            title: qsTr("Quit Hearth Music?")
            details: root.music.playing ? qsTr("The music stops.") : ""
            answers: [qsTr("Cancel"), qsTr("Quit")]
        }

        Question {
            about: Playing.OpeningDrives
            title: qsTr("Play the music of this USB drive?")
            details: qsTr("Then allow Hearth Music to access files, in the settings that open.")
            answers: [qsTr("Not now"),
                //: Lets the application read the drive.
                qsTr("Allow")]
        }

        Question {
            about: Playing.SigningOut
            title: qsTr("Sign out of your server?")
            details: root.music.server.plays ? qsTr("The music stops. It stays on the server.") : qsTr("Your music stays on the server.")
            answers: [qsTr("Cancel"), qsTr("Sign out")]
        }

        Question {
            about: Playing.RemovingDownloads
            title: qsTr("Remove the download of %n song(s)?", "", root.music.removed)
            details: qsTr("To listen away from home, download again.")
            answers: [qsTr("Cancel"),
                //: Removes the download.
                qsTr("Remove")]
        }

        UpdatesDialog {
            application: "Hearth Music"
            metrics: root.metrics
            buttonLabels: root.music.buttonLabels
            confirmsRight: root.music.confirmsRight
        }

        UpdateNotice {
            anchors.right: parent.right
            anchors.rightMargin: root.metrics.marginX
            y: 146 * root.metrics.unit
            atHome: !root.music.onPlayer && !root.music.typing && pages.onMenu && root.browse.section === Browse.Home && !root.covered
            metrics: root.metrics
        }
    }
}
