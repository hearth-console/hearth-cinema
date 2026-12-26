pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// The titles, a page at a time, over the picture of the one it is about.
Item {
    id: root

    required property Browser browser
    // As in Player.
    required property int buttonLabels
    required property bool confirmsRight

    readonly property WindowMetrics metrics: WindowMetrics {
        viewWidth: root.width
        viewHeight: root.height
    }
    // What the menu and the hints take at the bottom of an upright window.
    readonly property real footHeight: metrics.upright ? menu.footHeight + hints.room : 0
    readonly property bool inMenu: browser.menu >= 0
    readonly property bool inSettings: browser.page === Browse.Settings
    readonly property bool inSearch: browser.page === Browse.Search
    readonly property bool inTv: browser.page === Browse.Tv
    readonly property bool inList: browser.page === Browse.MyList
    // The page of the menu has a content of its own, without rows.
    readonly property bool inOther: inSettings || inSearch || inTv || inList
    readonly property bool empty: browser.edition > 0 && browser.isEmpty()
    // The seasons and the episodes of a series.
    readonly property bool listing: browser.depth > 0 && (browser.part === Browse.Seasons || browser.part === Browse.Episodes)
    // Something is over the page of the menu, which then stays as it was left.
    readonly property bool covered: browser.depth > 0 || browser.listing
    // The one whose page is opened.
    readonly property var title: browser.edition > 0 && browser.depth > 0 ? browser.openedTitle() : ({})
    // The one that the page of the menu is about. A finger, which goes anywhere,
    // does not change it.
    readonly property var feature: {
        if (browser.edition === 0 || inOther)
            return {};
        return metrics.upright && Touch.used ? browser.feature() : browser.titleAt(browser.row, browser.column);
    }

    // What has the focus in the guide of the television.
    readonly property var programme: browser.edition > 0 && inTv ? browser.programmeAt(browser.channel, browser.programme) : ({})

    function acceptOfTitle(): string {
        switch (browser.part) {
        case Browse.Alike:
            return qsTr("Open");
        case Browse.Episodes:
            return browser.aim === Browse.Episode ? qsTr("Watch") : qsTr("Choose");
        default:
            return browser.actionCount() > 0 ? qsTr("Choose") : "";
        }
    }

    FrameAnimation {
        running: root.browser.ticking
        onTriggered: root.browser.tick()
    }

    // The directions follow what is beside what.
    Binding {
        target: root.browser
        property: "upright"
        value: root.metrics.upright
    }

    Connections {
        target: root.browser

        function onConfirmed() {
            Motion.pressed();
        }
    }

    // The server may be back, or have something new.
    Timer {
        interval: (root.browser.offline ? 10 : 600) * 1000
        repeat: true
        running: !root.browser.playing
        onTriggered: root.browser.refresh()
    }

    Timer {
        interval: 20 * 1000
        repeat: true
        // What a channel shows is told over it too.
        running: root.inTv
        triggeredOnStart: true
        onTriggered: root.browser.passTime()
    }

    Navigation {
        id: pages

        anchors.fill: parent
        metrics: root.metrics
        above: {
            if (root.browser.failed)
                return "";
            if (root.browser.depth > 0)
                return `${root.listing ? "episodes" : "title"} ${root.browser.depth}`;
            return root.browser.listing ? "values" : "";
        }
        kinds: ({
                title: titlePage,
                episodes: episodes,
                values: values
            })
        onBackChosen: root.browser.touchBack()

        Bleed {
            Backdrop {
                anchors.fill: parent
                visible: !root.metrics.upright
                address: root.metrics.upright ? "" : root.feature.backdrop ?? root.programme.picture ?? ""
                metrics: root.metrics
                rows: true
                opacity: root.inSettings || root.inSearch || root.inList ? 0 : 1

                CrossFade on opacity {}
            }
        }

        HomeView {
            id: home

            anchors.fill: parent
            footHeight: root.footHeight
            shown: !root.inOther && !root.browser.failed
            browser: root.browser
            title: root.feature
            metrics: root.metrics
        }

        OtherPage {
            page: Browse.Settings
            content: SettingsView {
                footHeight: menu.footHeight + hints.room
                browser: root.browser
                metrics: root.metrics
            }
        }

        OtherPage {
            page: Browse.Search
            content: SearchView {
                footHeight: root.footHeight
                browser: root.browser
                metrics: root.metrics
            }
        }

        OtherPage {
            page: Browse.MyList
            content: Item {
                PosterGrid {
                    x: root.metrics.marginX - ringRoom
                    y: 130 * root.metrics.unit
                    page: Browse.MyList
                    room: parent.width - 2 * x
                    height: parent.height - y - root.footHeight
                    browser: root.browser
                    metrics: root.metrics
                    focused: !root.inMenu
                }
            }
        }

        OtherPage {
            page: Browse.Tv
            content: GuideView {
                browser: root.browser
                programme: root.programme
                footHeight: root.footHeight
                metrics: root.metrics
            }
        }

        Fading {
            // The menu goes on under the bars of the system, and fades there too.
            anchors.fill: parent
            anchors.leftMargin: -SafeArea.left
            anchors.topMargin: -SafeArea.top
            anchors.rightMargin: -SafeArea.right
            anchors.bottomMargin: -SafeArea.bottom
            shown: !root.browser.failed

            HomeMenu {
                id: menu

                anchors.leftMargin: SafeArea.left
                anchors.topMargin: SafeArea.top
                anchors.rightMargin: SafeArea.right
                anchors.bottomMargin: SafeArea.bottom
                upright: root.metrics.upright
                browser: root.browser
                metrics: root.metrics
            }
        }
    }

    // A page of the menu without rows.
    component OtherPage: MenuPage {
        required property int page

        showing: root.browser.page === page && !root.browser.failed && !root.empty ? "open" : ""
    }

    Component {
        id: titlePage

        TitleView {
            footHeight: hints.room
            browser: root.browser
            title: root.title
            metrics: root.metrics
        }
    }

    Component {
        id: episodes

        EpisodesView {
            browser: root.browser
            title: root.title
            metrics: root.metrics
        }
    }

    Component {
        id: values

        SettingValues {
            footHeight: hints.room
            browser: root.browser
            metrics: root.metrics
        }
    }

    BackButton {
        id: back

        // The pages have their own.
        wanted: root.browser.failed
        metrics: root.metrics
        onChosen: root.browser.touchBack()
    }

    // The first time, nothing is on the disk yet.
    Waiting {
        anchors.centerIn: parent
        expected: root.browser.awaited && !root.browser.failed && !root.browser.linking && !root.inSettings
        metrics: root.metrics
    }

    component Message: UiText {
        width: Math.min(implicitWidth, root.width - 2 * root.metrics.marginX)
        wrapMode: Text.WordWrap
        metrics: root.metrics
        textStyle: UiText.Heading
    }

    Message {
        anchors.centerIn: parent
        horizontalAlignment: Text.AlignHCenter
        visible: root.browser.failed || root.empty && !root.browser.awaited && !root.covered
        text: {
            if (root.browser.failed)
                return qsTr("The film server isn't answering.");
            //: "My list" is a button of these pages.
            return root.inList ? qsTr("Your list is empty. “My list” is on the page of each title.") : qsTr("There is nothing to watch here yet.");
        }
    }

    PillButton {
        anchors.horizontalCenter: parent.horizontalCenter
        y: parent.height / 2 + root.metrics.space6
        width: 420 * root.metrics.unit
        visible: Touch.used && root.browser.failed
        focused: false
        text: qsTr("Try again")
        metrics: root.metrics

        Tap {
            onTapped: root.browser.tryAgain()
        }
    }

    Message {
        // Beside the logo of a title page or what is looked for, or else under
        // the menu.
        width: Math.min(implicitWidth, root.width - 2 * root.metrics.marginX - (Touch.used && root.covered ? back.width + root.metrics.space4 : 0))
        x: root.browser.depth > 0 || root.inSearch ? root.width - width - root.metrics.marginX : root.metrics.marginX
        y: {
            if (root.browser.depth > 0)
                return 40 * root.metrics.unit;
            return (root.inSearch || root.metrics.upright ? 146 : 116) * root.metrics.unit;
        }
        visible: root.browser.offline && !root.browser.failed
        text: root.browser.away ? qsTr("The film server isn't answering. Here is what you can watch without it.") : qsTr("The film server isn't answering.")
        color: Tokens.textSecondary
        textStyle: UiText.Caption
    }

    UpdateNotice {
        anchors.right: parent.right
        anchors.rightMargin: root.metrics.marginX
        y: 146 * root.metrics.unit
        atHome: home.shown && !root.covered && root.browser.edition > 0 && !root.browser.playing && !root.browser.linking && !root.browser.asksForDrives
        metrics: root.metrics
    }

    RemovalDialog {
        browser: root.browser
        ofSeries: root.title.seasons !== undefined
        metrics: root.metrics
        buttonLabels: root.buttonLabels
        confirmsRight: root.confirmsRight
    }

    PlacesDialog {
        browser: root.browser
        metrics: root.metrics
        buttonLabels: root.buttonLabels
        confirmsRight: root.confirmsRight
    }

    FurtherDialog {
        browser: root.browser
        about: root.title
        metrics: root.metrics
        buttonLabels: root.buttonLabels
        confirmsRight: root.confirmsRight
    }

    Hints {
        id: hints

        footHeight: root.covered ? 0 : menu.footHeight
        wanted: root.browser.removing === 0 && root.browser.further < 0 && root.browser.places.length === 0 && !root.browser.asksForDrives && !Updates.open
        buttonLabels: root.buttonLabels
        confirmsRight: root.confirmsRight
        metrics: root.metrics
        accept: {
            if (root.browser.failed)
                return qsTr("Try again");
            if (root.browser.edition === 0)
                return "";
            if (root.browser.depth > 0)
                return root.acceptOfTitle();
            if (!root.inMenu && (root.browser.listing || root.inSearch && root.browser.searchPart !== Browse.Found))
                return qsTr("Choose");
            if (!root.inMenu && root.inTv) {
                const later = root.programme.name !== undefined && root.programme.from > root.browser.guideNow;
                //: What has the focus is for later: the channel is watched as it is now.
                return later ? qsTr("Watch the channel") : qsTr("Watch");
            }
            return root.inMenu || root.inSettings ? qsTr("Choose") : qsTr("Open");
        }
        back: {
            const inFound = root.inSearch && !root.inMenu && root.browser.searchPart === Browse.Found;
            if (root.browser.depth > 0 || root.browser.listing || root.metrics.upright && inFound)
                return qsTr("Back");
            if (!root.browser.failed && !root.inMenu)
                //: Goes to the menu at the top of the screen.
                return qsTr("Menu");
            if (root.browser.failed || root.browser.page === Browse.Home)
                //: Closes the application.
                return qsTr("Quit");
            //: The first page.
            return qsTr("Home");
        }
    }
}
