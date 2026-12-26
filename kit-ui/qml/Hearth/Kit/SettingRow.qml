import QtQuick
import Hearth.Design
import Hearth.Kit

// A line of the settings, or of the values of one.
RowFrame {
    id: root

    required focused
    required property string label
    // At its end.
    property string value
    // It has a check mark.
    property bool current: false
    // How far around it a finger may be, where nothing else is.
    property real reach: 0

    signal tapped

    Tap {
        margin: root.reach
        onTapped: root.tapped()
    }

    UiText {
        anchors.left: parent.left
        anchors.leftMargin: root.contentX
        anchors.right: end.left
        anchors.rightMargin: root.metrics.space3
        anchors.verticalCenter: parent.verticalCenter
        text: root.label
        elide: Text.ElideRight
        metrics: root.metrics
    }

    UiText {
        id: end

        anchors.right: parent.right
        anchors.rightMargin: root.metrics.rowPadding
        anchors.verticalCenter: parent.verticalCenter
        // The label comes first.
        width: Math.min(implicitWidth, root.width / 2)
        elide: Text.ElideRight
        text: root.value
        color: root.focused ? Tokens.textPrimary : Tokens.textSecondary
        metrics: root.metrics
    }

    Icon {
        anchors.right: parent.right
        anchors.rightMargin: root.metrics.rowPadding
        anchors.verticalCenter: parent.verticalCenter
        visible: root.current
        name: "check"
        size: root.metrics.chevronSize
        color: Tokens.textPrimary
    }
}
