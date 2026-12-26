pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// All the albums, or those of an artist.
Item {
    id: root

    required property Music music
    required property WindowMetrics metrics
    required property real footHeight
    // The place of the artist; -1 for all the albums.
    property int artist: -1

    readonly property Flickable scroller: grid.scroller
    readonly property int focusAt: (artist >= 0 ? music.browse.card : music.browse.focus) ?? 0
    readonly property var maker: music.edition, music.artistAt(artist)
    readonly property string name: maker.name ?? ""

    CoverGrid {
        id: grid

        anchors.fill: parent
        footHeight: root.footHeight
        music: root.music
        metrics: root.metrics
        entries: root.artist >= 0 ? root.maker.count ?? 0 : root.music.browse.albums
        place: root.focusAt

        delegate: CoverCard {
            required property int index

            readonly property var album: root.music.edition, root.artist >= 0 ? root.music.albumOf(root.artist, index) : root.music.albumAt(index)

            width: grid.cardWidth
            metrics: root.metrics
            cover: album.cover ?? ""
            title: Words.title(album)
            subtitle: root.artist >= 0 ? album.year ?? "" : Words.artist(album)
            downloaded: album.downloaded === true
            focused: !root.music.browse.inMenu && index === root.focusAt
            onChosen: root.music.touch(Touching.Cell, index, 0)
            onHeld: root.music.hold(Touching.Cell, index, 0)
        }
    }
}
