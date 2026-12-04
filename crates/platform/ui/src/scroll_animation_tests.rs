use gpui::{
    Context, IntoElement, MouseDownEvent, Render, ScrollDelta, ScrollHandle, ScrollMotion,
    ScrollWheelEvent, TestAppContext, TouchPhase, VisualTestContext, Window, div, point,
    prelude::*, px,
};
use std::{cell::Cell, rc::Rc, time::Duration};

#[test]
fn interpolation_conserves_both_axes_across_frame_rates_and_bursts() {
    for step in [1, 7, 16, 33, 200] {
        let mut motion = ScrollMotion::default();
        let mut total = point(px(0.), px(0.));
        motion.push(point(px(29.5), px(-91.25)), Duration::ZERO);
        for ms in (step..200).step_by(step as usize) {
            total += motion.advance(Duration::from_millis(ms));
        }
        total += motion.advance(Duration::from_millis(200));
        assert!((f32::from(total.x) - 29.5).abs() < 0.0001);
        assert!((f32::from(total.y) + 91.25).abs() < 0.0001);
        assert!(!motion.is_active());
    }
    let mut motion = ScrollMotion::default();
    motion.push(point(px(0.), px(-20.)), Duration::ZERO);
    let first = motion.advance(Duration::from_millis(50));
    motion.push(point(px(0.), px(-40.)), Duration::from_millis(50));
    let last = motion.advance(Duration::from_millis(250));
    assert_eq!(first.y + last.y, px(-60.));
}

#[test]
fn a_fast_wheel_stream_keeps_advancing_between_input_events() {
    let mut motion = ScrollMotion::default();
    motion.push(point(px(0.), px(-2.)), Duration::ZERO);
    for ms in 1..10 {
        motion.push(point(px(0.), px(-2.)), Duration::from_millis(ms));
    }
    let first = motion.advance(Duration::from_millis(10));
    assert!(first.y < px(0.));
    let last = motion.advance(Duration::from_millis(300));
    assert!((f32::from(first.y + last.y) + 20.).abs() < 0.0001);
}

#[test]
fn reversal_discards_only_the_opposing_axis_tail() {
    let mut motion = ScrollMotion::default();
    motion.push(point(px(20.), px(-40.)), Duration::ZERO);
    let first = motion.advance(Duration::from_millis(50));
    motion.push(point(px(10.), px(5.)), Duration::from_millis(50));
    let last = motion.advance(Duration::from_millis(250));
    assert_eq!(last.y, px(5.));
    assert_eq!(first.x + last.x, px(30.));
}

struct Host {
    scroll: ScrollHandle,
    inputs: Rc<Cell<usize>>,
    claim: bool,
}
impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let inputs = self.inputs.clone();
        let claim = self.claim;
        div()
            .id("scroll-test")
            .w(px(100.))
            .h(px(100.))
            .overflow_scroll()
            .text_size(px(20.))
            .line_height(px(20.))
            .track_scroll(&self.scroll)
            .on_scroll_wheel(move |_, _, cx| {
                inputs.set(inputs.get() + 1);
                if claim {
                    cx.stop_propagation();
                }
            })
            .child(div().w(px(1000.)).h(px(1000.)))
    }
}
fn frame(cx: &mut VisualTestContext, milliseconds: u64) {
    cx.executor()
        .advance_clock(Duration::from_millis(milliseconds));
    cx.update(|window, cx| window.draw(cx).clear());
}
fn wheel(cx: &mut VisualTestContext, delta: ScrollDelta, phase: TouchPhase) {
    cx.simulate_event(ScrollWheelEvent {
        position: point(px(20.), px(20.)),
        delta,
        touch_phase: phase,
        ..Default::default()
    });
}

#[gpui::test]
fn overflow_animates_once_and_native_momentum_never_gets_a_second_tail(cx: &mut TestAppContext) {
    cx.update(|cx| crate::init(cx, themes::ThemeKind::Dark));
    let scroll = ScrollHandle::new();
    let inputs = Rc::new(Cell::new(0));
    let (_, cx) = cx.add_window_view(|_, _| Host {
        scroll: scroll.clone(),
        inputs: inputs.clone(),
        claim: false,
    });
    frame(cx, 0);
    wheel(cx, ScrollDelta::Lines(point(-2., -3.)), TouchPhase::Moved);
    assert_eq!(scroll.offset(), point(px(0.), px(0.)));
    frame(cx, 10);
    assert!(scroll.offset().y < px(0.) && scroll.offset().y > px(-60.));
    frame(cx, 190);
    // The default container chooses the dominant axis.
    assert_eq!(scroll.offset().y, px(-60.));
    assert_eq!(inputs.get(), 1);
    for (phase, y) in [
        (TouchPhase::Started, -5.),
        (TouchPhase::Ended, 0.),
        (TouchPhase::Moved, -3.),
        (TouchPhase::Moved, -1.),
    ] {
        wheel(cx, ScrollDelta::Pixels(point(px(0.), px(y))), phase);
    }
    assert_eq!(scroll.offset().y, px(-69.));
    frame(cx, 500);
    assert_eq!(scroll.offset().y, px(-69.));
    assert_eq!(inputs.get(), 5);
}

#[gpui::test]
fn claimed_wheel_and_pointer_interrupt_do_not_replay_actions(cx: &mut TestAppContext) {
    cx.update(|cx| crate::init(cx, themes::ThemeKind::Dark));
    let scroll = ScrollHandle::new();
    let inputs = Rc::new(Cell::new(0));
    let (host, cx) = cx.add_window_view(|_, _| Host {
        scroll: scroll.clone(),
        inputs: inputs.clone(),
        claim: true,
    });
    frame(cx, 0);
    wheel(cx, ScrollDelta::Lines(point(0., -3.)), TouchPhase::Moved);
    frame(cx, 200);
    assert_eq!(inputs.get(), 1);
    assert_eq!(scroll.offset().y, px(0.));
    host.update(cx, |host, cx| {
        host.claim = false;
        cx.notify();
    });
    frame(cx, 0);
    wheel(cx, ScrollDelta::Lines(point(0., -3.)), TouchPhase::Moved);
    frame(cx, 10);
    let before = scroll.offset();
    cx.simulate_event(MouseDownEvent {
        position: point(px(20.), px(20.)),
        ..Default::default()
    });
    frame(cx, 200);
    assert_eq!(scroll.offset(), before);
    assert_eq!(inputs.get(), 2);
    wheel(cx, ScrollDelta::Lines(point(0., -3.)), TouchPhase::Moved);
    scroll.set_offset(point(px(0.), px(-300.)));
    frame(cx, 200);
    assert_eq!(scroll.offset().y, px(-300.));
}

struct Nested {
    outer: ScrollHandle,
    inner: ScrollHandle,
}
impl Render for Nested {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("outer-scroll")
            .w(px(100.))
            .h(px(100.))
            .overflow_y_scroll()
            .text_size(px(20.))
            .line_height(px(20.))
            .track_scroll(&self.outer)
            .child(
                div()
                    .id("inner-scroll")
                    .w(px(80.))
                    .h(px(80.))
                    .overflow_y_scroll()
                    .track_scroll(&self.inner)
                    .child(div().h(px(500.)).w(px(80.))),
            )
            .child(div().h(px(500.)).w(px(100.)))
    }
}
#[gpui::test]
fn nested_scroll_stays_with_child_and_bubbles_only_at_its_edge(cx: &mut TestAppContext) {
    cx.update(|cx| crate::init(cx, themes::ThemeKind::Dark));
    let outer = ScrollHandle::new();
    let inner = ScrollHandle::new();
    let (_, cx) = cx.add_window_view(|_, _| Nested {
        outer: outer.clone(),
        inner: inner.clone(),
    });
    frame(cx, 0);
    wheel(cx, ScrollDelta::Lines(point(0., -3.)), TouchPhase::Moved);
    frame(cx, 200);
    assert_eq!(inner.offset().y, px(-60.));
    assert_eq!(outer.offset().y, px(0.));
    inner.set_offset(point(px(0.), px(-420.)));
    frame(cx, 0);
    wheel(cx, ScrollDelta::Lines(point(0., -3.)), TouchPhase::Moved);
    frame(cx, 200);
    assert_eq!(inner.offset().y, px(-420.));
    assert_eq!(outer.offset().y, px(-60.));
}

#[gpui::test]
fn native_coast_stops_on_input_and_cannot_move_a_replacement_viewport(cx: &mut TestAppContext) {
    cx.update(|cx| crate::init(cx, themes::ThemeKind::Dark));
    let original = ScrollHandle::new();
    let replacement = ScrollHandle::new();
    let (host, cx) = cx.add_window_view(|_, _| Host {
        scroll: original.clone(),
        inputs: Rc::new(Cell::new(0)),
        claim: false,
    });
    frame(cx, 0);
    wheel(
        cx,
        ScrollDelta::Pixels(point(px(0.), px(-10.))),
        TouchPhase::Started,
    );
    assert_eq!(original.offset().y, px(-10.));
    let coast = ScrollWheelEvent {
        position: point(px(20.), px(20.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(-5.))),
        is_momentum: true,
        ..Default::default()
    };
    cx.simulate_event(coast.clone());
    assert_eq!(original.offset().y, px(-15.));
    cx.simulate_event(MouseDownEvent {
        position: point(px(20.), px(20.)),
        ..Default::default()
    });
    cx.simulate_event(coast.clone());
    assert_eq!(original.offset().y, px(-15.));
    wheel(
        cx,
        ScrollDelta::Pixels(point(px(0.), px(-10.))),
        TouchPhase::Started,
    );
    assert_eq!(original.offset().y, px(-25.));
    host.update(cx, |host, cx| {
        host.scroll = replacement.clone();
        cx.notify();
    });
    frame(cx, 0);
    // A direct gesture already in progress cannot migrate either.
    wheel(
        cx,
        ScrollDelta::Pixels(point(px(0.), px(-5.))),
        TouchPhase::Moved,
    );
    assert_eq!(replacement.offset().y, px(0.));
    cx.simulate_event(coast);
    assert_eq!(replacement.offset().y, px(0.));
    wheel(
        cx,
        ScrollDelta::Pixels(point(px(0.), px(-10.))),
        TouchPhase::Started,
    );
    assert_eq!(replacement.offset().y, px(-10.));
}
