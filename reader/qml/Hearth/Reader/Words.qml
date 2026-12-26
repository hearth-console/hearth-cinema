pragma Singleton

import QtQml

// The words for what `src/bridge/view.rs` names.
QtObject {
    // What a book is called in its series.
    function book(name: var): string {
        if (!name)
            return "";
        const place = numbered(name);
        if (place === "")
            return name.title;
        //: %1 is "Volume 3" or "Chapter 12", and %2 its own title.
        return name.title === "" ? place : qsTr("%1: %2").arg(place).arg(name.title);
    }

    // Where it stands in its series, for the little room under a cover.
    function shortly(name: var): string {
        return name ? numbered(name) || name.title : "";
    }

    // The same beside the name of the series, which a book that is alone in it has too.
    function inSeries(book: var): string {
        const name = shortly(book.name);
        return name === book.series ? "" : name;
    }

    // What a button that opens this book says.
    function toRead(book: var): string {
        if (!book)
            return "";
        const name = shortly(book.name);
        if (book.started)
            //: %1 is a book that the reader has started: "Volume 3".
            return qsTr("Resume %1").arg(name);
        if (book.finished)
            //: %1 is a book: "Volume 3".
            return qsTr("Read %1 again").arg(name);
        //: %1 is a book: "Volume 3".
        return qsTr("Read %1").arg(name);
    }

    function numbered(name: var): string {
        switch (name.kind) {
        case "volume":
            //: %1 is the number of a volume of comics.
            return qsTr("Volume %1").arg(name.number);
        case "chapter":
            //: %1 is the number of a chapter of a manga.
            return qsTr("Chapter %1").arg(name.number);
        default:
            return "";
        }
    }

    function number(number: int): string {
        return Number(number).toLocaleString(Qt.locale(), "f", 0);
    }

    // The pages that are seen, from 1, of all of them: `last` may be the first too.
    function pages(first: int, last: int, all: int): string {
        const some = last > first ? `${number(first)}–${number(last)}` : number(first);
        //: %1 is a page or two, "12" or "12–13", and %2 how many pages there are.
        return qsTr("%1 of %2").arg(some).arg(number(all));
    }

    // Where a book was left.
    function leftAt(place: var): string {
        if (!place)
            return "";
        if (place.finished)
            //: The place of a reader who has read a whole book.
            return qsTr("At the end");
        if (place.page === 1)
            //: The place of a reader who has not started a book.
            return qsTr("At the start");
        if (place.novel)
            //: How much of a novel is read, in percent.
            return qsTr("At %1%").arg(Math.max(1, Math.floor(place.read * 100)));
        //: The number of a page of comics.
        return qsTr("Page %1").arg(number(place.page));
    }

    // Where the reader is in a book.
    function place(book: var): string {
        //: %1 is a page of a book, and %2 how many pages it has.
        return book.page ? qsTr("Page %1 of %2").arg(number(book.page)).arg(number(book.pages)) : "";
    }

    function onDrives(): string {
        //: Comics of a drive that is plugged in.
        return qsTr("On the USB drive");
    }

    // What is wrong with a server, whose name is only told among several.
    function trouble(name: string, server = ""): string {
        switch (name) {
        case "unreachable":
            //: %1 is the name of a server.
            return server ? qsTr("The “%1” server isn't answering.").arg(server) : qsTr("The comic server isn't answering.");
        case "refused":
            //: %1 is the name of a server.
            return server ? qsTr("The “%1” server asks you to sign in again.").arg(server) : qsTr("The comic server asks you to sign in again.");
        case "failed":
            return qsTr("Something went wrong with your comics.");
        default:
            return "";
        }
    }
}
