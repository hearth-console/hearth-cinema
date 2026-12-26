import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// The titles, if there is a browser, and the player over them.
Item {
    id: root

    required property Player player
    required property Browser browser
    // There with the browser.
    required property Linker linker

    function press(button: int) {
        if (browser)
            browser.press(button);
        else
            player.press(button);
    }

    function release(button: int) {
        if (browser)
            browser.release(button);
        else
            player.release(button);
    }

    // The keys stand for the buttons of a controller.
    function button(key: int): int {
        switch (key) {
        case Qt.Key_Up:
            return Cinema.Up;
        case Qt.Key_Down:
            return Cinema.Down;
        case Qt.Key_Left:
            return Cinema.Left;
        case Qt.Key_Right:
            return Cinema.Right;
        case Qt.Key_Return:
            return Cinema.Confirm;
        case Qt.Key_Escape:
            return Cinema.Back;
        case Qt.Key_Tab:
            return Cinema.Menu;
        default:
            return -1;
        }
    }

    // Whether the key is for the text that the viewer types.
    function type(event: var, pressed: bool): bool {
        if (!browser || !browser.linking || !linker.entry.open)
            return false;
        if (pressed && browser.asksForDrives)
            return false;
        if (!event.isAutoRepeat)
            linker.key(event.key, event.text, pressed);
        return true;
    }

    focus: true
    Keys.onPressed: event => {
        if (Updates.open) {
            if (!event.isAutoRepeat)
                Updates.press(event.key);
            return;
        }
        if (type(event, true))
            return;
        const pressed = button(event.key);
        if (pressed >= 0 && !event.isAutoRepeat)
            press(pressed);
    }
    Keys.onReleased: event => {
        type(event, false);
        const released = button(event.key);
        if (released >= 0 && !event.isAutoRepeat)
            release(released);
    }

    // It stays off the bars of the system and the cutout of the screen.
    component Page: Loader {
        anchors.fill: parent
        anchors.leftMargin: SafeArea.left
        anchors.topMargin: SafeArea.top
        anchors.rightMargin: SafeArea.right
        anchors.bottomMargin: SafeArea.bottom
    }

    Page {
        active: root.browser !== null
        visible: playerView.opacity < 1
        sourceComponent: BrowserView {
            browser: root.browser
            buttonLabels: root.player.buttonLabels
            confirmsRight: root.player.confirmsRight
        }
    }

    Page {
        active: root.browser !== null
        sourceComponent: LinkView {
            shown: root.browser.linking
            linker: root.linker
            covered: root.browser.asksForDrives
            buttonLabels: root.player.buttonLabels
            confirmsRight: root.player.confirmsRight
        }
    }

    Page {
        active: root.browser !== null
        sourceComponent: DrivesDialog {
            browser: root.browser
            buttonLabels: root.player.buttonLabels
            confirmsRight: root.player.confirmsRight
        }
    }

    Page {
        active: root.browser !== null
        sourceComponent: UpdatesDialog {
            id: updates

            application: "Hearth Cinema"
            metrics: WindowMetrics {
                viewWidth: updates.width
                viewHeight: updates.height
            }
            buttonLabels: root.player.buttonLabels
            confirmsRight: root.player.confirmsRight
        }
    }

    PlayerView {
        id: playerView

        anchors.fill: parent
        shown: !root.browser || root.browser.playing
        leaving: Tokens.durationSlow
        browser: root.browser
        player: root.player
    }
}
