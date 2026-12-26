import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// What the buttons do among what there is to play.
Hints {
    id: root

    readonly property bool onMenu: music.browse.leaf === Browse.Nothing && music.browse.inMenu === true

    // What the element that has the focus among what there is to play does.
    function choose(): string {
        if (onMenu || music.browse.pages === 0 || music.browse.leaf === Browse.Settings)
            return qsTr("Choose");
        if (music.browse.leaf === Browse.Nothing && music.browse.section === Browse.Search) {
            if (!music.search.found)
                return qsTr("Choose");
            if (music.foundAt(music.search.row).about === Found.Songs)
                return qsTr("Listen");
        }
        if (music.browse.leaf !== Browse.Album && music.browse.leaf !== Browse.Playlist)
            return qsTr("Open");
        switch (music.browse.spot) {
        case Browse.Shuffle:
            return qsTr("Shuffle");
        case Browse.Download:
            if (music.browse.state === Browse.Absent)
                return qsTr("Download");
            //: Removes the download.
            return music.browse.state === Browse.Done ? qsTr("Remove") : qsTr("Cancel");
        case Browse.More:
            return qsTr("More");
        default:
            return qsTr("Listen");
        }
    }

    // Where the listener goes from there.
    function leave(): string {
        const browse = music.browse;
        if (browse.leaf !== Browse.Nothing)
            return qsTr("Back");
        if (browse.section === Browse.Home && (onMenu || browse.pages === 0))
            return qsTr("Quit");
        if (onMenu)
            return qsTr("Home");
        //: The bar at the top of the pages.
        return qsTr("Menu");
    }

    hints: {
        const browse = music.browse;
        const waits = browse.pages === 0 && !onMenu && (music.awaitingServer || !music.ready);
        const out = hint(HintBar.Back, leave());
        if (waits)
            return [out];
        //: What can be done with an album or a song.
        const options = browse.hasOptions ? [hint(HintBar.Menu, qsTr("Options"))] : [];
        return [out, ...options, hint(HintBar.Accept, choose())];
    }
}
