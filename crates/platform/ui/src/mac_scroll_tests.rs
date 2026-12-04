use gpui::{Modifiers, ScrollDelta, ScrollWheelEvent, TouchPhase, point, px};

// Public NSEventPhase bit values from AppKit, used by the production adapter.
const NONE: u64 = 0;
const BEGAN: u64 = 1;
const CHANGED: u64 = 4;
const ENDED: u64 = 8;
const CANCELLED: u64 = 16;
const MAY_BEGIN: u64 = 32;

fn event(precise: bool, phase: u64, momentum_phase: u64) -> ScrollWheelEvent {
    ScrollWheelEvent::from_appkit_scroll(
        point(px(40.), px(60.)),
        point(-0.25, 1.5),
        precise,
        phase,
        momentum_phase,
        Modifiers {
            control: true,
            shift: true,
            alt: true,
            platform: true,
            ..Modifiers::default()
        },
    )
}

#[test]
fn mac_discrete_mouse_retains_line_units_axes_and_all_modifiers() {
    let event = event(false, NONE, NONE);
    let ScrollDelta::Lines(delta) = event.delta else {
        panic!("a discrete wheel must reach common wheel easing in line units");
    };
    assert_eq!(delta, point(-0.25, 1.5));
    assert_eq!(event.position, point(px(40.), px(60.)));
    assert!(event.control && event.shift && event.alt && event.platform);
    assert!(matches!(event.touch_phase, TouchPhase::Moved));
    assert!(!event.is_momentum);
}

#[test]
fn mac_precise_mouse_and_trackpad_retain_native_subpixel_deltas() {
    let event = event(true, CHANGED, NONE);
    let ScrollDelta::Pixels(delta) = event.delta else {
        panic!("precise mice, including Magic Mouse, and trackpads use native pixels");
    };
    assert_eq!(delta, point(px(-0.25), px(1.5)));
    assert!(event.control && event.shift && event.alt && event.platform);
    assert!(!event.is_momentum);
}

#[test]
fn mac_finger_release_and_cancel_are_not_synthetic_momentum() {
    for phase in [ENDED, CANCELLED] {
        let event = event(true, phase, NONE);
        assert!(matches!(event.touch_phase, TouchPhase::Ended));
        assert!(!event.is_momentum);
        let ScrollDelta::Pixels(delta) = event.delta else {
            panic!("final direct sample must retain its original delta");
        };
        assert_eq!(delta, point(px(-0.25), px(1.5)));
    }
}

#[test]
fn mac_native_momentum_phases_are_marked_without_generating_extra_delta() {
    for momentum_phase in [BEGAN, CHANGED, ENDED, CANCELLED] {
        let event = event(true, NONE, momentum_phase);
        assert!(event.is_momentum);
        let ScrollDelta::Pixels(delta) = event.delta else {
            panic!("native momentum must remain a single pixel sample");
        };
        assert_eq!(delta, point(px(-0.25), px(1.5)));
    }
}

#[test]
fn mac_new_contact_and_tap_potential_begin_are_direct_gesture_starts() {
    for phase in [MAY_BEGIN, BEGAN, MAY_BEGIN | BEGAN] {
        let event = event(true, phase, NONE);
        assert!(matches!(event.touch_phase, TouchPhase::Started));
        assert!(!event.is_momentum);
    }
}
