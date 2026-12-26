pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// The letters on the left, and what is found on the right: the artists and the
// albums side by side, and the songs one under the other. In an upright window, the
// letters are at the bottom, under the thumb. A finger uses the keyboard of the
// system where it has one.
Item {
    id: root

    required property Music music
    required property WindowMetrics metrics

    required property real footHeight
    readonly property Flickable scroller: results

    readonly property var search: music.search
    readonly property bool focused: !music.browse.inMenu && !Touch.used
    readonly property real head: (metrics.upright ? 150 : 140) * metrics.unit

    function heading(about: int): string {
        switch (about) {
        case Found.Played:
            return qsTr("Recently played");
        case Found.Downloaded:
            //: Albums that were copied from the server.
            return qsTr("Downloaded");
        case Found.Artists:
            return qsTr("Artists");
        case Found.Albums:
            return qsTr("Albums");
        case Found.Songs:
            return qsTr("Songs");
        default:
            return qsTr("Recently added");
        }
    }

    Loader {
        id: field

        x: root.metrics.marginX
        y: root.head
        width: root.metrics.upright ? root.width - 2 * x : 504 * root.metrics.unit
        active: Touch.typesOnSystem
        sourceComponent: SystemField {
            metrics: root.metrics
            text: root.search.text
            // Under another page.
            held: root.music.browse.leaf !== Browse.Nothing || root.music.onPlayer || root.music.typing
            title: placeholder
            //: What can be looked for.
            placeholder: qsTr("Artist, album or song")
            inputMethodHints: Qt.ImhNoAutoUppercase
            enterKey: Qt.EnterKeySearch
            onEdited: text => root.music.lookFor(text)
            onAccepted: Qt.inputMethod.hide()
            Component.onCompleted: {
                // What was found stays in sight on the way back.
                if (text === "")
                    open();
            }
        }
    }

    LetterPad {
        id: pad

        x: root.metrics.marginX
        y: root.metrics.upright ? root.height - root.footHeight - height - root.metrics.space3 : root.head
        width: field.width
        visible: !Touch.typesOnSystem
        metrics: root.metrics
        focused: root.focused && !root.search.found
        key: root.search.key
        onTapped: key => root.music.touch(Touching.Letter, key, 0)
    }

    Row {
        id: typed

        x: results.x + root.metrics.marginX
        y: root.head
        height: 46 * root.metrics.unit
        spacing: 4 * root.metrics.unit
        visible: root.search.text !== "" && !Touch.typesOnSystem

        UiText {
            anchors.verticalCenter: parent.verticalCenter
            text: root.search.text
            metrics: root.metrics
            textStyle: UiText.Heading
        }

        // Where the next letter goes.
        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            width: 4 * root.metrics.unit
            height: parent.height
            color: Tokens.textPrimary
        }
    }

    UiText {
        x: typed.x
        y: results.y + root.metrics.space3
        visible: root.search.text !== "" && results.count === 0
        text: qsTr("Nothing matches.")
        color: Tokens.textSecondary
        metrics: root.metrics
    }

    FocusList {
        id: results

        readonly property real cardWidth: root.metrics.upright ? root.metrics.rowCardWidth(260 * root.metrics.unit) : 208 * root.metrics.unit
        readonly property real cardsHeight: cardWidth + root.metrics.space3 + 2 * root.metrics.captionLine + root.metrics.space4
        readonly property real headingHeight: 66 * root.metrics.unit

        x: root.metrics.upright ? 0 : 664 * root.metrics.unit - root.metrics.marginX
        width: parent.width - x
        y: {
            if (Touch.typesOnSystem && root.metrics.upright)
                return field.y + field.height + root.metrics.space3;
            return typed.visible ? typed.y + typed.height + root.metrics.space2 : root.head - root.metrics.space3;
        }
        height: (root.metrics.upright && pad.visible ? pad.y - root.metrics.space3 : parent.height - root.footHeight) - y
        clip: true
        entries: root.search.rows
        place: root.search.row
        preferredHighlightBegin: 0
        preferredHighlightEnd: height

        delegate: Column {
            id: line

            required property int index

            readonly property var row: root.music.edition, root.search, root.music.foundAt(index)
            readonly property bool current: root.focused && root.search.found && index === root.search.row

            width: results.width

            RowHeading {
                width: parent.width
                height: results.headingHeight
                visible: line.row.about !== Found.Songs || line.row.first === true
                metrics: root.metrics
                text: root.heading(line.row.about)
            }

            Loader {
                width: parent.width
                active: line.row.about !== undefined
                sourceComponent: line.row.about === Found.Songs ? oneSong : cards
            }

            Component {
                id: cards

                CardRow {
                    id: found

                    readonly property bool round: line.row.about === Found.Artists

                    height: results.cardsHeight
                    cardWidth: results.cardWidth
                    metrics: root.metrics
                    entries: line.row.count ?? 0
                    place: line.row.column ?? 0

                    delegate: CoverCard {
                        required property int index

                        readonly property int place: root.search, root.music.placeFound(line.index, index)
                        readonly property var hit: root.music.edition, found.round ? root.music.artistAt(place) : root.music.albumAt(place)

                        width: results.cardWidth
                        metrics: root.metrics
                        round: found.round
                        cover: hit.cover ?? ""
                        title: found.round ? hit.name ?? "" : Words.title(hit)
                        subtitle: found.round ? "" : Words.artist(hit)
                        downloaded: hit.downloaded === true
                        focused: line.current && index === found.place
                        onChosen: root.music.touch(Touching.Hit, line.index, index)
                        onHeld: root.music.hold(Touching.Hit, line.index, index)
                    }
                }
            }

            Component {
                // Not `song`, which each row has of its own.
                id: oneSong

                Item {
                    height: hit.height

                    SongRow {
                        id: hit

                        readonly property var album: root.music.edition, root.music.albumAt(line.row.album ?? -1)
                        readonly property var song: root.music.edition, root.music.song, root.music.songOf(line.row.album ?? -1, line.row.song ?? -1)

                        x: root.metrics.marginX - root.metrics.rowPadding
                        width: parent.width - 2 * x
                        metrics: root.metrics
                        cover: album.cover ?? ""
                        title: song.title ?? ""
                        about: [song.artist ?? Words.artist(album), album.title].filter(Boolean).join(" · ")
                        length: song.length ?? 0
                        playing: song.playing === true
                        downloaded: song.downloaded === true
                        focused: line.current
                        onChosen: root.music.touch(Touching.Hit, line.index, 0)
                        onAsked: root.music.hold(Touching.Hit, line.index, 0)
                    }
                }
            }
        }
    }
}
