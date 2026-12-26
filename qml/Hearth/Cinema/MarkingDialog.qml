import QtQuick
import Hearth.Kit
import Hearth.Cinema

// Asks before all the episodes of a series or of a season are marked.
QuestionDialog {
    id: root

    required property Browser browser

    // Kept while the dialog fades out.
    property bool ofSeason: false
    property bool watched: false

    shown: browser.marking > 0
    onShownChanged: {
        if (!shown)
            return;
        ofSeason = browser.marking === 2;
        watched = browser.markingWatched;
    }
    title: {
        if (ofSeason)
            return watched ? qsTr("Mark the whole season as watched?") : qsTr("Mark the whole season as unwatched?");
        return watched ? qsTr("Mark the whole series as watched?") : qsTr("Mark the whole series as unwatched?");
    }
    details: ""
    // The title says as what.
    answers: [qsTr("Cancel"), qsTr("Mark")]
    focusIndex: browser.markingAgreed ? 1 : 0
    onTapped: answer => browser.touch(Browse.Answer, 0, answer)
}
