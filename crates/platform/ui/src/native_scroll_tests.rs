use gpui::{NativeScrollStatus as Status, NativeScrollTracker, TouchPhase};

#[test]
fn native_coast_retains_ownership_of_final_idle_delta() {
    let mut motion = NativeScrollTracker::default();
    let (delta, finished) = motion.sample([0.25, -2.0], Status::Direct);
    let delta = delta.unwrap();
    assert_eq!(delta.delta, [0.25, -2.0]);
    assert!(matches!(delta.touch_phase, TouchPhase::Started));
    assert!(!delta.is_momentum);
    assert!(!finished);

    let (delta, finished) = motion.sample([0.75, -3.0], Status::Coasting);
    let delta = delta.unwrap();
    assert_eq!(delta.delta, [0.5, -1.0]);
    assert!(matches!(delta.touch_phase, TouchPhase::Moved));
    assert!(delta.is_momentum);
    assert!(!finished);

    let (delta, finished) = motion.sample([1.0, -3.25], Status::Idle);
    let delta = delta.unwrap();
    assert_eq!(delta.delta, [0.25, -0.25]);
    assert!(
        delta.is_momentum,
        "the final coast fragment must retain native ownership"
    );
    assert!(finished);
}

#[test]
fn short_gesture_already_idle_finishes_without_a_second_sample() {
    let mut motion = NativeScrollTracker::default();
    let (delta, finished) = motion.sample([0.0, -0.5], Status::Idle);
    assert_eq!(delta.unwrap().delta, [0.0, -0.5]);
    assert!(finished);
}

#[test]
fn stationary_contact_waits_and_invalid_transform_does_not_poison_next_delta() {
    let mut motion = NativeScrollTracker::default();
    let (delta, finished) = motion.sample([0.0; 2], Status::Idle);
    assert!(delta.is_none());
    assert!(!finished);
    let (delta, _) = motion.sample([f32::NAN, 1.0], Status::Direct);
    assert!(delta.is_none());
    let (delta, _) = motion.sample([-0.5, 0.25], Status::Direct);
    assert_eq!(delta.unwrap().delta, [-0.5, 0.25]);
    let (delta, finished) = motion.sample([0.25, -0.5], Status::Stopped);
    assert_eq!(delta.unwrap().delta, [0.75, -0.75]);
    assert!(finished);
}

#[test]
fn new_contact_resets_coast_and_uses_its_native_transform_baseline() {
    let mut motion = NativeScrollTracker::default();
    motion.sample([1.0, 2.0], Status::Coasting);
    motion.reset([20.0, 30.0]);
    assert!(!motion.has_motion());
    assert!(!motion.has_started());
    let (delta, finished) = motion.sample([19.75, 30.5], Status::Direct);
    let delta = delta.unwrap();
    assert_eq!(delta.delta, [-0.25, 0.5]);
    assert!(matches!(delta.touch_phase, TouchPhase::Started));
    assert!(!delta.is_momentum);
    assert!(!finished);
}

#[test]
fn native_status_observation_finishes_zero_transform_short_pan() {
    let mut motion = NativeScrollTracker::default();
    motion.observe_status(Status::Direct);
    let (delta, finished) = motion.sample([0.0; 2], Status::Idle);
    assert!(delta.is_none());
    assert!(
        finished,
        "a recognized zero-transform pan must release its frame timer"
    );
}

#[test]
fn native_status_observation_preserves_coast_without_an_intermediate_frame() {
    let mut motion = NativeScrollTracker::default();
    motion.observe_status(Status::Direct);
    motion.observe_status(Status::Coasting);
    let (delta, finished) = motion.sample([0.25, -0.5], Status::Idle);
    assert!(delta.unwrap().is_momentum);
    assert!(finished);
    motion.reset([0.0; 2]);
    motion.observe_status(Status::Coasting);
    motion.observe_status(Status::Direct);
    let (delta, _) = motion.sample([0.5, 0.0], Status::Direct);
    assert!(!delta.unwrap().is_momentum);
}

#[test]
fn final_pointer_release_flush_keeps_gesture_completed_between_timer_ticks() {
    let mut motion = NativeScrollTracker::default();
    assert!(!motion.has_motion(), "no timer sample has run yet");
    // Native status callbacks and the final transform are drained on release
    // before applying the no-motion cleanup decision.
    motion.observe_status(Status::Direct);
    let (delta, finished) = motion.sample([0.25, -1.5], Status::Idle);
    assert_eq!(delta.unwrap().delta, [0.25, -1.5]);
    assert!(motion.has_motion());
    assert!(finished);
}
