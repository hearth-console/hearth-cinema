import QtQuick
import Hearth.Design

// Fades in and out as one picture, and leaves faster than it comes, so that the
// texts of two pages do not mix.
Item {
    id: root

    required property bool shown
    property int coming: Tokens.durationSlow
    property int leaving: Tokens.durationFast
    // From how far on the right it slides in, and out.
    property real travel: 0
    property real away: 0
    // Nothing under it can be seen, if it is opaque.
    readonly property bool whole: opacity === 1 && away === 0

    // It is wholly there, or wholly gone.
    signal settled

    function follow() {
        fade.to = shown ? 1 : 0;
        fade.duration = shown ? coming : leaving;
        fade.easing.type = shown ? Tokens.easingMove : Tokens.easingExit;
        fade.restart();
        if (travel === 0 && away === 0)
            return;
        if (shown && opacity === 0)
            away = travel;
        slide.to = shown ? 0 : travel;
        slide.duration = shown ? Tokens.durationSlow : leaving;
        slide.easing.type = fade.easing.type;
        slide.restart();
    }

    onShownChanged: follow()
    Component.onCompleted: {
        if (shown)
            follow();
    }

    opacity: 0
    visible: opacity > 0
    layer.enabled: opacity > 0 && opacity < 1

    transform: Translate {
        x: root.away
    }

    readonly property bool moves: fade.running || slide.running

    onMovesChanged: {
        if (!moves)
            settled();
    }

    NumberAnimation {
        id: slide

        target: root
        property: "away"
    }

    NumberAnimation {
        id: fade

        target: root
        property: "opacity"
    }
}
