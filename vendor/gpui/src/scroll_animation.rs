use crate::{App, EntityId, Pixels, PlatformInput, Point, ScrollDelta, Window, point, px};
use std::time::{Duration, Instant};

/// Stable owner of an animated scroll position. Input events are never replayed.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScrollAnimationKey {
    /// A custom view owns the scroll position.
    Entity(EntityId),
    /// A toolkit scroll state held alive by its update callback.
    Shared(usize),
}

/// Distance-conserving wheel interpolation, independent of the frame rate.
#[derive(Default)]
pub struct ScrollMotion {
    remaining: Point<Pixels>,
    last: Duration,
    deadline: Duration,
}

impl ScrollMotion {
    /// Adds wheel distance, discarding the old tail on an axis reversal.
    pub fn push(&mut self, delta: Point<Pixels>, now: Duration) {
        if !self.is_active() {
            self.last = now;
        }
        for (remaining, delta) in [
            (&mut self.remaining.x, delta.x),
            (&mut self.remaining.y, delta.y),
        ] {
            if f32::from(*remaining) * f32::from(delta) < 0. {
                *remaining = px(0.);
            }
            *remaining += delta;
        }
        let milliseconds = if cfg!(target_os = "windows") {
            200
        } else if cfg!(target_os = "macos") {
            50
        } else {
            150
        };
        self.deadline = now + Duration::from_millis(milliseconds);
    }

    /// Advances one frame; the final frame delivers the exact remaining distance.
    pub fn advance(&mut self, now: Duration) -> Point<Pixels> {
        let progress = if now >= self.deadline {
            1.
        } else {
            now.saturating_sub(self.last).as_secs_f32()
                / self
                    .deadline
                    .saturating_sub(self.last)
                    .as_secs_f32()
                    .max(f32::EPSILON)
        };
        let fraction = 1. - (1. - progress).powi(3);
        let delta = self.remaining * fraction;
        self.remaining -= delta;
        self.last = now;
        delta
    }

    /// Whether another display frame is needed.
    pub fn is_active(&self) -> bool {
        self.remaining != point(px(0.), px(0.))
    }
}

type Update = Box<dyn FnMut(Point<Pixels>, &mut Window, &mut App) -> bool>;
struct Animation {
    motion: ScrollMotion,
    update: Update,
}
#[derive(Default)]
pub(crate) struct ScrollAnimations {
    origin: Option<Instant>,
    active: Option<(ScrollAnimationKey, Animation)>,
    accepted_input: bool,
    native_input: bool,
    native_momentum: bool,
    native_gesture_active: bool,
    native_interrupted: bool,
    native_owner: Option<ScrollAnimationKey>,
}

impl Window {
    /// Animate an accepted content scroll. Call only after routing wheel commands.
    /// Native pixel streams (including OS momentum) are applied exactly once.
    /// Windows compatibility wheel streams use bounded easing, never a second fling.
    pub fn animate_scroll(
        &mut self,
        key: ScrollAnimationKey,
        source: ScrollDelta,
        delta: Point<Pixels>,
        cx: &mut App,
        mut update: impl FnMut(Point<Pixels>, &mut Window, &mut App) -> bool + 'static,
    ) {
        if !self.accept_scroll_target(key) {
            return;
        }
        self.scroll_animations.accepted_input = true;
        if matches!(source, ScrollDelta::Pixels(_)) {
            self.scroll_animations.active = None;
            update(delta, self, cx);
            return;
        }
        if delta == point(px(0.), px(0.)) {
            return;
        }
        let now = cx.background_executor().now();
        let origin = *self.scroll_animations.origin.get_or_insert(now);
        if self
            .scroll_animations
            .active
            .as_ref()
            .is_some_and(|(owner, _)| *owner != key)
        {
            self.scroll_animations.active = None;
        }
        let (_, animation) = self.scroll_animations.active.get_or_insert_with(|| {
            (
                key,
                Animation {
                    motion: ScrollMotion::default(),
                    update: Box::new(|_, _, _| false),
                },
            )
        });
        animation.motion.push(delta, now.duration_since(origin));
        animation.update = Box::new(update);
        self.refresh();
    }

    /// Claims native gesture ownership without changing its original delta.
    /// A coast cannot migrate to a new viewport after its original target closes.
    pub fn accept_scroll_target(&mut self, key: ScrollAnimationKey) -> bool {
        let state = &mut self.scroll_animations;
        if state.native_input {
            if state.native_momentum || state.native_gesture_active && state.native_owner.is_some()
            {
                return !state.native_interrupted && state.native_owner == Some(key);
            }
            state.native_owner = Some(key);
        }
        true
    }

    pub(crate) fn interrupt_native_scroll(&mut self) {
        self.scroll_animations.native_interrupted = true;
    }

    pub(crate) fn advance_scroll_animations(&mut self, cx: &mut App) {
        let Some(origin) = self.scroll_animations.origin else {
            return;
        };
        let now = cx.background_executor().now().duration_since(origin);
        let Some((key, mut animation)) = self.scroll_animations.active.take() else {
            return;
        };
        let delta = animation.motion.advance(now);
        if delta != point(px(0.), px(0.)) && !(animation.update)(delta, self, cx) {
            return;
        }
        if animation.motion.is_active() {
            self.scroll_animations.active = Some((key, animation));
            self.on_next_frame(|window, _| window.refresh());
        }
    }

    /// Interrupt pending wheel motion, for example when a view changes input mode.
    pub fn cancel_scroll_animations(&mut self) {
        self.scroll_animations.active = None;
    }

    pub(crate) fn finish_scroll_input(&mut self, input: &PlatformInput) {
        if matches!(input, PlatformInput::ScrollWheel(event) if !event.is_momentum && matches!(event.touch_phase, crate::TouchPhase::Ended))
        {
            self.scroll_animations.native_gesture_active = false;
        }
        if matches!(input, PlatformInput::ScrollWheel(_)) && !self.scroll_animations.accepted_input
        {
            self.cancel_scroll_animations();
        }
    }

    pub(crate) fn cancel_scroll_for_input(&mut self, input: &PlatformInput) {
        if let PlatformInput::ScrollWheel(event) = input {
            let state = &mut self.scroll_animations;
            state.accepted_input = false;
            state.native_input = matches!(event.delta, ScrollDelta::Pixels(_));
            state.native_momentum = event.is_momentum;
            if !state.native_input {
                state.native_owner = None;
                state.native_gesture_active = false;
            } else if !event.is_momentum && matches!(event.touch_phase, crate::TouchPhase::Started)
            {
                state.native_owner = None;
                state.native_gesture_active = true;
                state.native_interrupted = false;
            }
            if !state.native_gesture_active
                && !event.is_momentum
                && !matches!(event.touch_phase, crate::TouchPhase::Ended)
            {
                state.native_interrupted = false;
            }
        }
        let cancel = match input {
            PlatformInput::MouseDown(_)
            | PlatformInput::KeyDown(_)
            | PlatformInput::MouseExited(_) => true,
            PlatformInput::MouseMove(event) => event.pressed_button.is_some(),
            PlatformInput::ScrollWheel(event) => matches!(event.delta, ScrollDelta::Pixels(_)),
            _ => false,
        };
        if cancel {
            self.scroll_animations.active = None;
            if !matches!(input, PlatformInput::ScrollWheel(_)) {
                self.interrupt_native_scroll();
            }
        }
    }
}
