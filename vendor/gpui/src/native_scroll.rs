use crate::{Modifiers, Pixels, Point, ScrollDelta, ScrollWheelEvent, TouchPhase, px};

/// The native gesture state reported by a platform scrolling API.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeScrollStatus {
    /// No manipulation is running; a completed gesture may have its final delta.
    Idle,
    /// Fingers are directly manipulating the content.
    Direct,
    /// The operating system is advancing its own inertia animation.
    Coasting,
    /// Input processing has stopped or the viewport has been disabled.
    Stopped,
}

/// A change in the native content translation, in the platform's coordinate units.
pub struct NativeScrollDelta {
    /// Translation since the previous valid sample, preserving fractions.
    pub delta: [f32; 2],
    /// The first movement starts the gesture; subsequent samples move it.
    pub touch_phase: TouchPhase,
    /// Native inertia, including its final sample after the native state becomes idle.
    pub is_momentum: bool,
}

/// Converts native absolute translations into a single stream of gesture deltas.
/// It adds no synthetic inertia or interpolation.
#[derive(Default)]
pub struct NativeScrollTracker {
    translation: [f32; 2],
    saw_motion: bool,
    sent_begin: bool,
    coasting: bool,
}

impl NativeScrollTracker {
    /// Starts a new gesture from its current native transform.
    pub fn reset(&mut self, translation: [f32; 2]) {
        *self = Self {
            translation,
            ..Self::default()
        };
    }

    /// Whether native movement has started, even if its first delta was zero.
    pub fn has_motion(&self) -> bool {
        self.saw_motion
    }

    /// Whether a nonzero movement has been emitted for this gesture.
    pub fn has_started(&self) -> bool {
        self.sent_begin
    }

    /// Records a native state transition even when no transform sample was
    /// produced. This preserves short manipulations that start and finish
    /// between two frame updates, and retains ownership of final coast deltas.
    pub fn observe_status(&mut self, status: NativeScrollStatus) {
        match status {
            NativeScrollStatus::Direct => {
                self.saw_motion = true;
                self.coasting = false;
            }
            NativeScrollStatus::Coasting => {
                self.saw_motion = true;
                self.coasting = true;
            }
            NativeScrollStatus::Idle | NativeScrollStatus::Stopped => {}
        }
    }

    /// Samples native content translation and returns a delta plus completion.
    /// A final idle sample retains prior inertia ownership until direct input or
    /// `reset` starts another gesture. Invalid transforms do not replace the last
    /// valid position. Stationary contacts remain pending until native completion.
    pub fn sample(
        &mut self,
        next: [f32; 2],
        status: NativeScrollStatus,
    ) -> (Option<NativeScrollDelta>, bool) {
        self.observe_status(status);
        let mut delta = None;
        let distance = [next[0] - self.translation[0], next[1] - self.translation[1]];
        if next
            .iter()
            .chain(distance.iter())
            .all(|value| value.is_finite())
        {
            self.translation = next;
            if distance != [0.0; 2] {
                self.saw_motion = true;
                let touch_phase = if self.sent_begin {
                    TouchPhase::Moved
                } else {
                    self.sent_begin = true;
                    TouchPhase::Started
                };
                delta = Some(NativeScrollDelta {
                    delta: distance,
                    touch_phase,
                    is_momentum: self.coasting,
                });
            }
        }
        let finished = (self.saw_motion && status == NativeScrollStatus::Idle)
            || status == NativeScrollStatus::Stopped;
        (delta, finished)
    }
}

impl ScrollWheelEvent {
    /// Converts AppKit scrolling deltas without inferring the physical device.
    /// `phase` and `momentum_phase` are NSEventPhase bit masks. Precise mice and
    /// trackpads retain pixel deltas; coarse wheel deltas retain line units.
    /// Finger release is independent of native momentum and starts no fling.
    pub fn from_appkit_scroll(
        position: Point<Pixels>,
        delta: Point<f32>,
        precise: bool,
        phase: u64,
        momentum_phase: u64,
        modifiers: Modifiers,
    ) -> Self {
        // NSEventPhase values are defined by AppKit; keep their interpretation
        // platform independent so the production adapter is checked in all CI.
        const BEGAN: u64 = 1 << 0;
        const ENDED: u64 = 1 << 3;
        const CANCELLED: u64 = 1 << 4;
        const MAY_BEGIN: u64 = 1 << 5;
        let touch_phase = if phase & (ENDED | CANCELLED) != 0 {
            TouchPhase::Ended
        } else if phase & (BEGAN | MAY_BEGIN) != 0 {
            TouchPhase::Started
        } else {
            TouchPhase::Moved
        };
        Self {
            position,
            delta: if precise {
                ScrollDelta::Pixels(delta.map(px))
            } else {
                ScrollDelta::Lines(delta)
            },
            touch_phase,
            is_momentum: momentum_phase != 0,
            modifiers,
        }
    }
}
