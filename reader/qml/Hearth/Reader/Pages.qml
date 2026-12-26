pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// The pages of the menu, and those that are open over them.
Navigation {
    id: root

    required property Reader reader
    // A dialog has the focus.
    required property bool covered

    readonly property bool inMenu: reader.menu.focus >= 0
    // What the menu takes at the bottom.
    readonly property real footHeight: menu.footHeight

    function back(): string {
        if (!inMenu)
            //: Goes to the menu.
            return qsTr("Menu");
        return reader.root === Reading.Home ? qsTr("Quit") : qsTr("Home");
    }

    function accept(): string {
        const inSettings = !inMenu && reader.root === Reading.Settings;
        if (inSettings && reader.settings.focus === 1)
            return reader.settings.pairs ? qsTr("Turn off") : qsTr("Turn on");
        return inMenu || inSettings ? qsTr("Choose") : qsTr("Open");
    }

    above: reader.above
    kinds: ({
            grid: grid,
            series: series,
            servers: servers,
            asking: asking,
            pages: book
        })
    onBackChosen: reader.goBack()

    HomeView {
        id: home

        anchors.fill: parent
        shown: root.reader.root === Reading.Home
        reader: root.reader
        metrics: root.metrics
        covered: root.covered
        headHeight: menu.headHeight
        footHeight: root.footHeight
    }

    MenuPage {
        showing: root.reader.root === Reading.Library ? `library ${root.reader.library.key}` : ""
        content: GridPage {
            reader: root.reader
            view: root.reader.library
            metrics: root.metrics
            focused: !root.covered && !root.inMenu
            ofMenu: true
            footHeight: root.footHeight
        }
    }

    MenuPage {
        showing: root.reader.root === Reading.Settings ? "settings" : ""
        content: SettingsPage {
            reader: root.reader
            metrics: root.metrics
            covered: root.covered || root.inMenu
        }
    }

    HomeMenu {
        id: menu

        reader: root.reader
        metrics: root.metrics
        covered: root.covered
        upright: root.metrics.upright
        scrolled: home.shown ? home.scrolled : 0
    }

    Hints {
        reader: root.reader
        metrics: root.metrics
        anchors.bottomMargin: root.footHeight
        note: root.reader.root === Reading.Library ? Words.trouble(root.reader.library.trouble ?? "", root.reader.library.server) : ""
        hints: [
            {
                button: HintBar.Back,
                label: root.back()
            },
            {
                button: HintBar.Accept,
                label: root.accept()
            }
        ]
    }

    Component {
        id: grid

        GridPage {
            reader: root.reader
            view: root.reader.grid
            metrics: root.metrics
            focused: !root.covered
        }
    }

    Component {
        id: series

        SeriesPage {
            reader: root.reader
            metrics: root.metrics
            covered: root.covered
        }
    }

    Component {
        id: servers

        ServersPage {
            reader: root.reader
            metrics: root.metrics
            covered: root.covered
        }
    }

    Component {
        id: asking

        AskingPage {
            reader: root.reader
            metrics: root.metrics
            covered: root.covered
        }
    }

    Component {
        id: book

        PagesView {
            reader: root.reader
            metrics: root.metrics
            covered: root.covered
        }
    }
}
