pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit

// The pages of an application. Those of its menu are in it, with the menu, and stay
// as they were left under the others. Each of the others comes as a whole over them,
// with its way back, and leaves as a still picture.
Item {
    id: root

    required property WindowMetrics metrics
    // The page that is seen over the menu: its kind, and what tells it from another
    // of its kind; empty for none.
    required property string above
    // How a page of each kind is made. Such a page may say that it is not `ready` to
    // be seen, the `name` to read beside its way back, what its `scroller` is and
    // whether it goes `behind` that in any window, that it `leads` back by itself, or
    // that it is itself `overPicture`, and be told when it is `seen`.
    required property var kinds
    default property alias pages: under.data

    signal backChosen

    Bleed {
        Rectangle {
            anchors.fill: parent
            color: Tokens.bgBase
        }
    }

    Item {
        id: under

        anchors.fill: parent
        enabled: root.above === ""
        visible: !over.whole
    }

    Passage {
        id: over

        // What scrolls goes on under the bars of the system.
        anchors.fill: parent
        anchors.leftMargin: -SafeArea.left
        anchors.topMargin: -SafeArea.top
        anchors.rightMargin: -SafeArea.right
        anchors.bottomMargin: -SafeArea.bottom
        covers: true
        showing: root.above

        Scene {
            id: scene

            readonly property Flickable scroller: loader.item?.scroller ?? null

            ready: loader.item?.ready ?? true
            // What takes longer comes in its place later.
            patience: 200
            // As the pages of a phone, whose words then do not mix.
            coming: root.metrics.upright ? Tokens.durationFast : Tokens.durationSlow
            travel: root.metrics.upright ? 0.1 * width : 0

            Rectangle {
                anchors.fill: parent
                color: Tokens.bgBase
            }

            Item {
                anchors.fill: parent
                anchors.leftMargin: SafeArea.left
                anchors.topMargin: SafeArea.top
                anchors.rightMargin: SafeArea.right
                anchors.bottomMargin: SafeArea.bottom

                Loader {
                    id: loader

                    anchors.fill: parent
                    active: scene.current
                    sourceComponent: root.kinds[scene.showing.split(" ")[0]]
                }

                Binding {
                    target: loader.item
                    when: loader.item?.seen !== undefined
                    property: "seen"
                    value: scene.arrived
                }

                TopShade {
                    visible: root.metrics.upright || (loader.item?.behind ?? false)
                    metrics: root.metrics
                    scrolled: scene.scroller === null ? 0 : scene.scroller.contentY - scene.scroller.originY + scene.scroller.topMargin
                }

                PageTitle {
                    metrics: root.metrics
                    text: loader.item?.name ?? ""
                }

                BackButton {
                    // Above the names of the pages.
                    y: (root.metrics.upright ? 34 : 24) * root.metrics.unit
                    implicitHeight: (root.metrics.upright ? 88 : 60) * root.metrics.unit
                    metrics: root.metrics
                    wanted: !(loader.item?.leads ?? false)
                    overPicture: loader.item?.overPicture ?? false
                    onChosen: root.backChosen()
                }
            }
        }
    }
}
