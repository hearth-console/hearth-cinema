import QtQuick
import Hearth.Design
import Hearth.Kit

// The title of a page that is over those of the menu, beside its way back.
UiText {
    id: root

    readonly property real side: (metrics.upright ? 88 : 60) * metrics.unit

    x: metrics.marginX + (Touch.used ? side + metrics.space4 : 0)
    y: (metrics.upright ? 34 : 24) * metrics.unit + (side - height) / 2
    width: parent.width - x - metrics.marginX
    elide: Text.ElideRight
    textStyle: UiText.Title
}
