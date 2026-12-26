pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// The pages of a book, and what the reader can call over them.
Item {
    id: root

    required property Reader reader
    required property WindowMetrics metrics
    required property bool covered

    readonly property var view: reader.reading
    readonly property bool leads: true

    readonly property bool isText: view.display === "text"

    Bleed {
        visible: root.isText

        Rectangle {
            anchors.fill: parent
            color: Paper.colour(root.view.theme ?? "")
        }
    }

    Loader {
        anchors.fill: parent
        // The contents are over all of the pages.
        enabled: root.view.over !== "contents"
        sourceComponent: {
            if (root.view.display === undefined)
                return null;
            return root.view.display === "strip" ? strip : spreads;
        }
    }

    Component {
        id: spreads

        SpreadPages {
            reader: root.reader
            metrics: root.metrics
            ink: root.isText ? `${Paper.ink(root.view.theme)}`.slice(-6) : ""
        }
    }

    Component {
        id: strip

        StripPages {
            reader: root.reader
            metrics: root.metrics
        }
    }

    Waiting {
        anchors.centerIn: parent
        metrics: root.metrics
        expected: root.isText && root.view.waiting === true
    }

    UiText {
        x: ((root.view.over === "text" && root.view.textBeside ? 2 / 3 : 1) * parent.width - width) / 2
        y: parent.height - 48 * root.metrics.unit - height / 2
        visible: root.isText && root.view.isCounted === true && root.view.counted === true
        metrics: root.metrics
        textStyle: UiText.Label
        color: Qt.alpha(Paper.ink(root.view.theme ?? ""), 0.7)
        text: visible ? Words.pages(root.view.first, root.view.last, root.view.pages) : ""
    }

    PagesControls {
        anchors.fill: parent
        reader: root.reader
        metrics: root.metrics
        shown: root.view.controls === true && !root.isText
    }

    TextControls {
        anchors.fill: parent
        reader: root.reader
        metrics: root.metrics
        shown: root.view.over === "controls"
    }

    TextContents {
        anchors.fill: parent
        reader: root.reader
        metrics: root.metrics
        shown: root.view.over === "contents"
    }

    TextSettings {
        anchors.fill: parent
        reader: root.reader
        metrics: root.metrics
        shown: root.view.over === "text"
    }

    PagesEnd {
        anchors.fill: parent
        reader: root.reader
        metrics: root.metrics
        shown: root.view.ended === true
        covered: root.covered
    }
}
