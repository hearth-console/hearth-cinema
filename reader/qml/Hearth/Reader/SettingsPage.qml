pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

Item {
    id: root

    required property Reader reader
    required property WindowMetrics metrics
    required property bool covered

    readonly property var view: reader.settings

    UiText {
        id: header

        x: root.metrics.marginX
        // Under the menu.
        y: 150 * root.metrics.unit
        metrics: root.metrics
        textStyle: UiText.Title
        text: qsTr("Settings")
    }

    QuitButton {
        anchors.right: parent.right
        anchors.rightMargin: root.metrics.marginX
        anchors.verticalCenter: header.verticalCenter
        metrics: root.metrics
        onChosen: root.reader.quit()
    }

    Column {
        x: root.metrics.lineX
        y: header.y + header.height + root.metrics.space5
        width: root.metrics.upright ? root.width - 2 * x : Math.min(1290 * root.metrics.unit, root.width - 2 * x)
        spacing: root.metrics.space3

        Setting {
            place: 0
            //: Those that have the comics and the novels of the reader.
            label: qsTr("Servers")
            details: qsTr("Komga, Kavita, Jellyfin or OPDS, on a computer of your home or elsewhere. Several can be linked.")
            value: root.view.servers.length > 0 ? root.view.servers.join(", ") :
            //: No server is linked yet.
            qsTr("Link")
        }

        Setting {
            place: 1
            label: qsTr("Two pages side by side")
            details: qsTr("When the screen is wide enough. Each series can be read otherwise: open the options while you read.")

            Toggle {
                anchors.right: parent?.right
                anchors.rightMargin: root.metrics.rowPadding
                anchors.verticalCenter: parent?.verticalCenter
                metrics: root.metrics
                on: root.view.pairs === true
            }
        }

        Setting {
            place: root.view.drives
            visible: place >= 0
            label: qsTr("USB drives")
            details: qsTr("The system decides whether Hearth Reader can show the books of a drive.")
            value: root.view.mayReadDrives ?
            //: Whether the application may read the USB drives.
            qsTr("Allowed") :
            //: Whether the application may read the USB drives.
            qsTr("Not allowed")
        }

        Setting {
            place: root.view.updates
            visible: place >= 0
            //: The newer versions of the application.
            label: qsTr("Updates")
            details: UpdateWords.details()
            value: UpdateWords.state()
        }
    }

    component Setting: Column {
        id: setting

        required property int place
        required property string label
        required property string details
        property alias value: line.value
        default property alias end: line.data

        width: parent.width
        spacing: root.metrics.space2

        SettingRow {
            id: line

            width: parent.width
            height: Math.max(implicitHeight, root.metrics.leastTouch)
            metrics: root.metrics
            label: setting.label
            focused: !root.covered && !Touch.used && root.view.focus === setting.place
            onTapped: root.reader.choose(setting.place, 0)
        }

        UiText {
            x: root.metrics.rowPadding
            width: parent.width - 2 * x
            visible: text !== ""
            bottomPadding: root.metrics.space4
            wrapMode: Text.Wrap
            metrics: root.metrics
            textStyle: UiText.Label
            color: Tokens.textSecondary
            text: setting.details
        }
    }
}
