pragma Singleton

import QtQuick
import Hearth.Cinema

// What starts a title, or goes on with it.
QtObject {
    // As Browser.openedTitle() describes it.
    function action(title: var): string {
        const goesOn = title.progress > 0;
        if (title.season === undefined)
            return goesOn ? qsTr("Resume") : qsTr("Watch");
        //: The season and the episode of a series.
        const place = qsTr("S%1 E%2").arg(title.season).arg(title.episode);
        //: %1 is an episode, such as S1 E2, that the viewer has started.
        return (goesOn ? qsTr("Resume %1") :
            //: %1 is an episode, such as S1 E2.
            qsTr("Watch %1")).arg(place);
    }

    // What says that something was watched, or not.
    function mark(watched: bool): string {
        return watched ? qsTr("Mark as watched") : qsTr("Mark as unwatched");
    }

    // The season of this number, 0 for the specials, or none.
    function season(number: var): string {
        if (number === undefined)
            //: The episodes of a series that belong to no season.
            return qsTr("Other episodes");
        if (number === 0)
            //: The episodes of a series outside of its seasons.
            return qsTr("Specials");
        //: The number of a season.
        return qsTr("Season %1").arg(number);
    }

    // What is in the menu of a title, of Browse.Action.
    function further(action: int): string {
        if (action === Browse.Restart)
            //: Plays the film, or the episode, again from its beginning.
            return qsTr("Restart");
        //: The row of the home with the films and the series under way.
        return qsTr("Remove from “Continue watching”");
    }
}
