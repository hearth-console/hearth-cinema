pragma Singleton

import QtQuick
import Hearth.Design
import Hearth.Cinema

// What is said of the copy of a film or of an episode, which
// Browser.filmDownload() describes.
QtObject {
    // Path data, for what the confirm button does with a copy in this state.
    function icon(state: var): string {
        if (state === undefined)
            return Icons.path("download-simple");
        return Icons.path(state === Browse.Downloaded ? "trash" : "x");
    }

    // Empty when there is none.
    function progress(download: var): string {
        switch (download.state) {
        case undefined:
            return "";
        case Browse.Copying:
            //: How much of a film is downloaded.
            return qsTr("%1%").arg(Math.floor(download.progress * 100));
        case Browse.Downloaded:
            return Qt.locale().formattedDataSize(download.size, 1, Locale.DataSizeSIFormat);
        case Browse.NoRoom:
            //: Said of a download.
            return qsTr("Not enough space");
        case Browse.WaitingForWifi:
            //: Said of a download that does not use mobile data.
            return qsTr("Waiting for Wi-Fi");
        case Browse.Gone:
            //: Said of a download that the server has no more.
            return qsTr("No longer available");
        default:
            //: Said of a download that has not started.
            return qsTr("Waiting");
        }
    }
}
