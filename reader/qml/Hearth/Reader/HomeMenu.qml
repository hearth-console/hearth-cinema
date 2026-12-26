pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// The settings, the search, the home and the categories.
Menu {
    id: root

    required property Reader reader
    // A dialog has the focus.
    required property bool covered

    readonly property var view: reader.menu

    component Entry: MenuEntry {
        required property int place

        metrics: root.metrics
        focused: !root.covered && !Touch.used && root.view.focus === place
        current: root.view.current === place
        onChosen: root.reader.chooseTop(place)
    }
    component SearchEntry: Entry {
        place: 1
        icon: "magnifying-glass"
    }

    start: Entry {
        place: 0
        disc: root.upright
        width: height
        reach: (root.upright ? 14 : 20) * root.metrics.unit
        icon: "gear-six"
    }

    end: SearchEntry {
        visible: root.upright
        disc: true
        reach: 14 * root.metrics.unit
    }

    SearchEntry {
        visible: !root.upright
    }

    Entry {
        place: 2
        stacked: root.upright
        width: root.upright ? Math.max(root.entryWidth, implicitWidth) : implicitWidth
        icon: "house"
        text: qsTr("Home")
    }

    Repeater {
        // All but the settings, the search and the home before them.
        model: root.view.count - 3

        Entry {
            required property int index

            readonly property var category: root.reader.homeEdition, root.reader.homeTopAt(place)

            place: index + 3
            //: All the comics of a drive that is plugged in.
            text: category.name ?? qsTr("USB drive")
            icon: category.name === undefined ? "usb" : "books"
            stacked: root.upright
            width: root.upright ? Math.max(root.entryWidth, implicitWidth) : implicitWidth
        }
    }
}
