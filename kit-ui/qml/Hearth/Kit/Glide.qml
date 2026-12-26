import QtQuick
import Hearth.Design
import Hearth.Kit

// Has a view follow the finger, and go on alone after it, as those of Android.
// The view keeps what it does with a finger that is on it; its own way of going on
// starts at half of the speed of the finger and brakes at once. A view goes one way.
FrameAnimation {
    id: root

    required property Flickable view

    property bool across: false
    // A finger moves the view, threw it, or sent it back to its start.
    readonly property bool slides: view.moving || running || lift.running
    // How far it went already, in whole pixels of the screen.
    property real gone: 0
    // Where it left the view.
    property real last: 0
    // It has hit the end of the view, and comes back to it.
    property bool back: false
    // The finger that is on the view stopped it.
    property bool caught: false
    // The view starts its own way of going on, which this one replaces.
    property bool replaces: false

    readonly property Fling fling: Fling {}

    function here(): real {
        return across ? view.contentX : view.contentY;
    }

    function place(to: real): void {
        if (across)
            view.contentX = to;
        else
            view.contentY = to;
    }

    // How far the view is past its end.
    function pulled(): real {
        return across ? view.horizontalOvershoot : view.verticalOvershoot;
    }

    // Sends the view back to its start.
    function rise(): void {
        halt();
        view.cancelFlick();
        lift.restart();
    }

    readonly property NumberAnimation lift: NumberAnimation {
        target: root.view
        property: "contentY"
        to: root.view.originY - root.view.topMargin
        duration: Tokens.durationSlow
        easing.type: Tokens.easingMove
    }

    // The view stays where it is, or at its end.
    function halt(): void {
        stop();
        lift.stop();
        const past = pulled();
        // A view that stops at its bounds tells the bound.
        if (past !== 0)
            place(here() - (view.boundsMovement === Flickable.StopAtBounds ? 0 : past));
    }

    // Something else moves the view.
    function yieldView(): void {
        stop();
        lift.stop();
        if (pulled() !== 0)
            view.returnToBounds();
    }

    // What is over the view may have taken the press, which then did not stop it.
    function letGo(): void {
        if (view.flicking)
            view.cancelFlick();
    }

    function start(across: bool): void {
        root.across = across;
        replaces = Touch.isFinger();
        if (!replaces || pulled() !== 0)
            return;
        const speed = Touch.speed();
        gone = 0;
        back = false;
        last = here();
        // The content goes the other way than what is seen of it.
        if (fling.start(-(across ? speed.x : speed.y)))
            restart();
    }

    onTriggered: {
        // The view only rounds it.
        if (Math.abs(here() - last) >= 1) {
            yieldView();
            return;
        }
        const way = fling.next();
        if (back) {
            // `Stretch` shows it, and the content stays at the end.
            place(last + way);
        } else {
            const ratio = view.Screen.devicePixelRatio;
            const now = Math.round(way * ratio) / ratio;
            place(here() + now - gone);
            gone = now;
            last = here();
            if (pulled() !== 0) {
                if (view.boundsMovement !== Flickable.StopAtBounds) {
                    halt();
                    return;
                }
                back = true;
                fling.hit();
            }
        }
        if (fling.isOver())
            halt();
    }

    readonly property Connections ofView: Connections {
        target: root.view

        // The view waits for the finger to go some way, and forgets all of it.
        function onDragStarted(): void {
            // One that was caught follows the whole way already.
            if (!Touch.isFinger() || root.caught)
                return;
            root.across = root.view.draggingHorizontally;
            const travel = root.across ? Touch.travel().x : Touch.travel().y;
            const waited = Application.styleHints.startDragDistance;
            root.place(root.here() - Math.sign(travel) * Math.max(0, Math.abs(travel) - waited));
        }

        function onDraggingHorizontallyChanged(): void {
            if (!root.view.draggingHorizontally)
                root.start(true);
        }

        function onDraggingVerticallyChanged(): void {
            if (!root.view.draggingVertically)
                root.start(false);
        }

        function onFlickStarted(): void {
            if (!root.replaces)
                return;
            root.replaces = false;
            root.view.cancelFlick();
            if (root.pulled() !== 0)
                root.view.returnToBounds();
        }
    }

    readonly property Connections ofTouch: Connections {
        target: Touch

        // The view then takes the finger at once, and nothing in it is tapped, as
        // when it goes on by itself.
        function onPressed(x: real, y: real): void {
            root.replaces = false;
            root.caught = false;
            root.lift.stop();
            if (!root.running || !root.view.contains(root.view.mapFromItem(null, x, y)))
                return;
            root.halt();
            if (root.back)
                return;
            const speed = -Math.sign(root.gone) * 1000;
            root.view.flick(root.across ? speed : 0, root.across ? 0 : speed);
            root.caught = root.view.flicking;
            Qt.callLater(root.letGo);
        }

        // The view follows the focus again.
        function onUsedChanged(): void {
            if (!Touch.used)
                root.yieldView();
        }
    }
}
