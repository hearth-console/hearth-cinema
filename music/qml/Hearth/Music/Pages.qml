pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Kit
import Hearth.Music

// What there is to play: the pages of the menu, and those that are open over them.
Navigation {
    id: root

    required property Music music
    // What the song that plays takes over the bottom of each page, in an upright
    // window.
    required property real barHeight

    readonly property var browse: music.browse
    readonly property bool onMenu: browse.leaf === Browse.Nothing
    // What the menu takes at the bottom of the page that is seen.
    readonly property real menuHeight: onMenu ? menu.footHeight : 0
    // All that can bring some music has answered.
    readonly property bool settled: music.ready && !music.awaitingServer

    // What a page leaves at its bottom, over what the menu takes there.
    function footOver(menuHeight: real): real {
        if (!metrics.upright)
            return 110 * metrics.unit;
        return menuHeight + barHeight + (Touch.used ? 0 : 100 * metrics.unit) + metrics.space5;
    }

    function kind(): string {
        switch (browse.leaf) {
        case Browse.Settings:
            return "settings";
        case Browse.Artist:
            return "artist";
        case Browse.Album:
            return "album";
        default:
            return "playlist";
        }
    }

    above: onMenu ? "" : `${kind()} ${browse.depth}`
    kinds: ({
            settings: settings,
            artist: artist,
            album: album,
            playlist: playlist
        })
    onBackChosen: music.goBack()

    Section {
        id: home

        page: Browse.Home
        content: HomePage {
            footHeight: root.footOver(menu.footHeight)
            music: root.music
            metrics: root.metrics
        }
    }

    Section {
        id: albums

        page: Browse.Albums
        content: AlbumsPage {
            footHeight: root.footOver(menu.footHeight)
            music: root.music
            metrics: root.metrics
        }
    }

    Section {
        id: artists

        page: Browse.Artists
        content: ArtistsPage {
            footHeight: root.footOver(menu.footHeight)
            music: root.music
            metrics: root.metrics
        }
    }

    Section {
        id: playlists

        page: Browse.Playlists
        content: PlaylistsPage {
            footHeight: root.footOver(menu.footHeight)
            music: root.music
            metrics: root.metrics
        }
    }

    Section {
        page: Browse.Search
        content: SearchPage {
            footHeight: root.footOver(menu.footHeight)
            music: root.music
            metrics: root.metrics
        }
    }

    Waiting {
        anchors.centerIn: parent
        metrics: root.metrics
        expected: root.browse.pages === 0 && !root.settled
    }

    NoMusic {
        anchors.centerIn: parent
        width: parent.width - 2 * root.metrics.marginX
        visible: root.browse.pages === 0 && root.settled
        music: root.music
        metrics: root.metrics
    }

    HomeMenu {
        id: menu

        metrics: root.metrics
        music: root.music
        upright: root.metrics.upright
        scrolled: [home, albums, artists, playlists].reduce((down, section) => Math.max(down, section.scrolled), 0)
    }

    component Section: MenuPage {
        // A Browse.Section.
        required property int page

        showing: root.browse.pages > 0 && root.browse.section === page ? "open" : ""
    }

    Component {
        id: settings

        SettingsPage {
            music: root.music
            metrics: root.metrics
        }
    }

    Component {
        id: artist

        AlbumsPage {
            footHeight: root.footOver(0)
            music: root.music
            metrics: root.metrics
            artist: root.browse.artist ?? -1
        }
    }

    Component {
        id: album

        AlbumPage {
            footHeight: root.footOver(0)
            music: root.music
            metrics: root.metrics
        }
    }

    Component {
        id: playlist

        PlaylistPage {
            footHeight: root.footOver(0)
            music: root.music
            metrics: root.metrics
        }
    }
}
