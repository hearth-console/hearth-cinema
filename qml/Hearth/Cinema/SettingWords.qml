import QtQml
import Hearth.Kit
import Hearth.Cinema

// What the settings and their values are called.
QtObject {
    function name(setting: int): string {
        switch (setting) {
        case Browse.Voices:
            return qsTr("Language of the voices");
        case Browse.Subtitles:
            return qsTr("Language of the subtitles");
        case Browse.SubtitlesSize:
            return qsTr("Size of the subtitles");
        case Browse.NextEpisode:
            return qsTr("At the end of an episode");
        case Browse.Companion:
            //: Then the name of who watches with the viewer.
            return qsTr("Watch with");
        case Browse.ConfirmButton:
            //: The button that chooses in menus.
            return qsTr("Confirm button");
        case Browse.Drives:
            //: Whether the application may read them.
            return qsTr("USB drives");
        case Browse.MobileData:
            //: Whether the downloads may use it.
            return qsTr("Downloads on mobile data");
        case Browse.Updates:
            //: The newer versions of the application.
            return qsTr("Updates");
        default:
            return "";
        }
    }

    // As Browser.settingAt() and Browser.valueAt() describe it.
    function value(described: var): string {
        if (described.language)
            return described.language.charAt(0).toLocaleUpperCase() + described.language.slice(1);
        if (described.original)
            //: The voices in the language in which each film was made.
            return qsTr("Original version");
        if (described.goesOn !== undefined)
            //: What happens at the end of an episode.
            return described.goesOn ? qsTr("Play the next one") :
            //: What happens at the end of an episode.
            qsTr("Offer the next one");
        if (described.person)
            return described.person;
        if (described.nobody)
            //: Nobody watches with the viewer.
            return qsTr("Nobody");
        if (described.someoneElse)
            //: To watch with the viewer.
            return qsTr("Someone else");
        if (described.printed !== undefined)
            //: The button that confirms.
            return described.printed ? qsTr("Follow the controller") : qsTr("Bottom button");
        if (described.allowed !== undefined)
            //: Whether the application may read the USB drives.
            return described.allowed ? qsTr("Allowed") :
            //: Whether the application may read the USB drives.
            qsTr("Not allowed");
        if (described.mobileData !== undefined)
            //: Whether the downloads may use mobile data.
            return described.mobileData ? qsTr("Allowed", "downloads") :
            //: Whether the downloads may use mobile data.
            qsTr("Not allowed", "downloads");
        if (described.updates)
            return UpdateWords.state();
        switch (described.size) {
        case Browse.Small:
            //: The size of the subtitles.
            return qsTr("Small");
        case Browse.Medium:
            //: The size of the subtitles.
            return qsTr("Medium");
        case Browse.Large:
            //: The size of the subtitles.
            return qsTr("Large");
        default:
            //: The viewer likes to have no subtitles.
            return qsTr("None");
        }
    }
}
