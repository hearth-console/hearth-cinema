import QtQuick
import Hearth.Kit
import Hearth.Cinema

// The options of what has the focus: a title, an episode or a season.
QuestionDialog {
    id: root

    required property Browser browser

    // Kept while the dialog fades out.
    property list<int> choices: []
    property string name: ""

    shown: browser.options >= 0
    onShownChanged: {
        if (!shown)
            return;
        choices = browser.optionChoices();
        const about = browser.optionAbout();
        name = about.name ?? WatchWords.season(about.season);
    }
    stacked: true
    title: name
    details: ""
    answers: [qsTr("Close"), ...choices.map(watched => WatchWords.mark(watched))]
    focusIndex: Math.max(0, browser.options)
    onTapped: answer => browser.touch(Browse.Answer, 0, answer)
}
