import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// What plays, at the bottom of what there is to play, and the button that goes
// there.
Rectangle {
    id: root

    required property Music music
    required property WindowMetrics metrics

    // A finger stops the song there, in an upright window.
    width: metrics.upright ? parent.width : 514 * metrics.unit
    height: (metrics.upright ? 104 : 80) * metrics.unit
    radius: metrics.radiusMedium
    color: Tokens.bgElevated

    Tap {
        gesturePolicy: TapHandler.ReleaseWithinBounds
        onTapped: root.music.goToPlayer()
    }

    CardPicture {
        id: cover

        x: root.metrics.space3
        anchors.verticalCenter: parent.verticalCenter
        width: (root.metrics.upright ? 72 : 56) * root.metrics.unit
        height: width
        radius: root.metrics.radiusSmall
        metrics: root.metrics
        address: root.music.song.cover ?? ""

        NoCover {
            visible: cover.address === "" || cover.status === Image.Error
        }
    }

    UiText {
        anchors.left: cover.right
        anchors.leftMargin: root.metrics.space3
        anchors.right: glyph.visible ? glyph.left : toggle.left
        anchors.rightMargin: root.metrics.space3
        anchors.verticalCenter: parent.verticalCenter
        metrics: root.metrics
        textStyle: UiText.Label
        elide: Text.ElideRight
        text: root.music.song.title ?? ""
    }

    ToggleButton {
        id: toggle

        anchors.right: parent.right
        anchors.rightMargin: root.metrics.space2
        anchors.verticalCenter: parent.verticalCenter
        implicitWidth: visible ? root.height : 0
        implicitHeight: root.height
        music: root.music
        metrics: root.metrics
    }

    ButtonGlyph {
        id: glyph

        anchors.right: toggle.left
        anchors.rightMargin: root.metrics.space3
        anchors.verticalCenter: parent.verticalCenter
        visible: !Touch.used
        name: ControllerGlyphs.glyph(Controller.TopButton, root.music.buttonLabels)
        size: root.metrics.glyphSize
        color: Tokens.textPrimary
    }

    ProgressBar {
        anchors.left: cover.right
        anchors.leftMargin: root.metrics.space3
        anchors.right: glyph.visible ? glyph.left : toggle.left
        anchors.rightMargin: root.metrics.space3
        anchors.bottom: parent.bottom
        anchors.bottomMargin: root.metrics.space2
        height: root.metrics.space1
        music: root.music
    }
}
