use super::TreeRow;
use crate::expandable::{RowFrame, RowPlace};
use gpui::{
    App, Bounds, Context, Div, Element, ElementId, Fill, GlobalElementId, Hitbox,
    InspectorElementId, InteractiveElement as _, IntoElement, LayoutId, Modifiers, Pixels, Render,
    Styled as _, TestAppContext, VisualTestContext, Window, point, px,
};
use std::{cell::RefCell, rc::Rc};

type Paints = Rc<RefCell<Vec<Option<Fill>>>>;

// Observe the resolved style with the same id/hitbox used by Div::paint.
// This includes GPUI hover refinements, unlike debug selectors or base style.
struct PaintProbe {
    div: Div,
    paints: Paints,
}

impl IntoElement for PaintProbe {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

impl Element for PaintProbe {
    type RequestLayoutState = <Div as Element>::RequestLayoutState;
    type PrepaintState = <Div as Element>::PrepaintState;
    fn id(&self) -> Option<ElementId> {
        Element::id(&self.div)
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.div.source_location()
    }
    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.div.request_layout(id, inspector, window, cx)
    }
    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Hitbox> {
        self.div.prepaint(id, inspector, bounds, layout, window, cx)
    }
    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        hitbox: &mut Option<Hitbox>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let style = self
            .div
            .interactivity()
            .compute_style(id, hitbox.as_ref(), window, cx);
        self.paints.borrow_mut().push(style.background);
        self.div
            .paint(id, inspector, bounds, layout, hitbox, window, cx);
    }
}

struct Fixture {
    selected: bool,
    inject_hover: bool,
    backgrounds: Paints,
}

impl Render for Fixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let row = TreeRow::new(
            RowFrame {
                scroll_x: px(0.0),
                view_width: px(240.0),
                control_x: px(12.0),
                content_end: px(160.0),
            },
            RowPlace::Tree { content: px(240.0) },
        )
        .selected(self.selected)
        .focused(true);
        let mut div = row.render(cx).w(px(240.0));
        if self.inject_hover {
            div = div.hover(|style| style.bg(gpui::rgb(0xff0000)));
        }
        PaintProbe {
            div,
            paints: self.backgrounds.clone(),
        }
    }
}

fn sample(cx: &mut VisualTestContext, backgrounds: &Paints, x: f32, y: f32) -> Option<Fill> {
    cx.simulate_mouse_move(point(px(x), px(y)), None, Modifiers::none());
    cx.run_until_parked();
    backgrounds.borrow_mut().clear();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    backgrounds.borrow().last().expect("row painted").clone()
}

#[gpui::test]
fn unselected_paint_background_ignores_hover(cx: &mut TestAppContext) {
    cx.update(|cx| crate::init(cx, themes::ThemeKind::Dark));
    let backgrounds = Paints::default();
    let (fixture, cx) = cx.add_window_view(|_, _| Fixture {
        selected: false,
        inject_hover: false,
        backgrounds: backgrounds.clone(),
    });
    let outside = sample(cx, &backgrounds, 300.0, 100.0);
    let inside = sample(cx, &backgrounds, 200.0, 10.0);
    assert_eq!(inside, outside, "pointer must not fill the empty row area");
    assert_eq!(inside, None);

    fixture.update(cx, |fixture, cx| {
        fixture.selected = true;
        cx.notify();
    });
    assert_eq!(sample(cx, &backgrounds, 200.0, 10.0), inside);
    // Selection is a separate layer; its colors are covered by the role test.
    assert!(cx.debug_bounds("tree-selection").is_some());

    // Sensitivity control: a hover fill without any debug selector must be
    // visible to this probe. Restoring it in TreeRow makes the first equality fail.
    fixture.update(cx, |fixture, cx| {
        fixture.selected = false;
        fixture.inject_hover = true;
        cx.notify();
    });
    let outside = sample(cx, &backgrounds, 300.0, 100.0);
    let inside = sample(cx, &backgrounds, 200.0, 10.0);
    assert_ne!(
        inside, outside,
        "probe must detect an actual GPUI hover fill"
    );
}
