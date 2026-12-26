import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// What a book or a series is, in a few words.
Column {
    id: root

    // As `featured` of `src/bridge/view.rs` describes it.
    required property var featured
    required property WindowMetrics metrics

    component Line: UiText {
        width: root.width
        visible: text !== ""
        elide: Text.ElideRight
        wrapMode: Text.Wrap
        metrics: root.metrics
    }

    spacing: metrics.space3

    Line {
        // Beside the cover, long titles have little room in an upright window.
        textStyle: root.metrics.upright ? UiText.Title : UiText.Display
        maximumLineCount: root.metrics.upright ? 3 : 1
        text: root.featured.series ?? root.featured.title ?? ""
    }

    Line {
        color: Tokens.textSecondary
        textStyle: UiText.Label
        maximumLineCount: root.metrics.upright ? 2 : 1
        text: {
            const about = root.featured;
            const book = Words.inSeries(about);
            //: How many books a series has.
            const books = !about.name && about.books ? qsTr("%n book(s)", "", about.books) : "";
            const genres = (about.genres ?? []).slice(0, 3).join(", ");
            const authors = (about.authors ?? []).slice(0, 2).join(", ");
            return [book || books, Words.place(about), genres, authors].filter(Boolean).join(" · ");
        }
    }

    Line {
        width: Math.min(root.metrics.readingWidth, root.width)
        textStyle: UiText.Body
        maximumLineCount: 3
        text: root.featured.summary ?? ""
    }
}
