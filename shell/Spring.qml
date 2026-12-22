// A number that follows `target` like a critically damped spring: starts softly,
// settles slowly, never overshoots. It keeps its speed when the target changes on
// the way, so a panel turns around without a jerk. Solved exactly for the time of
// each frame: SpringAnimation goes in steps of 16 ms, uneven on fast screens.
import QtQuick

FrameAnimation {
    id: spring
    property real target: 0
    /// Milliseconds until 1 % of the way is left.
    property real settle: Motion.enter
    /// Closer than this counts as arrived.
    property real precision: 0.0005
    /// Jump to the target instead of moving.
    property bool still: false
    property real value: 0
    property real velocity: 0
    property bool ready: false

    function jump() {
        stop();
        velocity = 0;
        value = target;
    }
    onTargetChanged: if (ready) { if (still) jump(); else start(); }
    Component.onCompleted: { jump(); ready = true; }

    onTriggered: {
        // A slow frame, like the first one of a new window, delays the movement
        // instead of skipping a part of it.
        const time = Math.min(frameTime, 1 / 30);
        const stiffness = 6640 / settle;
        const distance = value - target;
        const push = velocity + stiffness * distance;
        const decay = Math.exp(-stiffness * time);
        value = target + (distance + push * time) * decay;
        velocity = (velocity - stiffness * push * time) * decay;
        if (Math.abs(value - target) < precision && Math.abs(velocity) < precision * 20) jump();
    }
}
