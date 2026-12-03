//! The default tree row highlights selection, independently of pointer motion.

use gpui::{
    Context, InteractiveElement as _, IntoElement, Modifiers, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, TestAppContext, VisualTestContext, Window, div,
    point, px,
};
use themes::UiRole;
use ui::expandable::{RowFrame, RowPlace};
use ui::theme::ThemeExt as _;
use ui::tree_row::TreeRow;

fn row() -> TreeRow {
    TreeRow::new(
        RowFrame {
            scroll_x: px(0.0),
            view_width: px(240.0),
            control_x: px(12.0),
            content_end: px(160.0),
        },
        RowPlace::Tree { content: px(240.0) },
    )
}

#[derive(Default)]
struct Tree {
    selected: Option<usize>,
}

impl Render for Tree {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(240.0)).children((0..2).map(|ix| {
            row()
                .selected(self.selected == Some(ix))
                .focused(true)
                .render(cx)
                .id(ix)
                .child(div().relative().child("icon  label"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.selected = Some(ix);
                    cx.notify();
                }))
        }))
    }
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
}

#[gpui::test]
fn default_tree_has_no_pointer_highlight_and_selection_stays_on_its_row(cx: &mut TestAppContext) {
    cx.update(|cx| ui::init(cx, themes::ThemeKind::Dark));
    let (tree, cx) = cx.add_window_view(|_, _| Tree::default());
    draw(cx);
    // Row whitespace, icon, label, and outside; no selection yet.
    for (x, y) in [(220.0, 10.0), (15.0, 10.0), (60.0, 10.0), (300.0, 100.0)] {
        cx.simulate_mouse_move(point(px(x), px(y)), None, Modifiers::none());
        draw(cx);
        assert!(cx.debug_bounds("tree-selection").is_none());
    }
    tree.update(cx, |tree, cx| {
        tree.selected = Some(0);
        cx.notify();
    });
    draw(cx);
    let selected = cx.debug_bounds("tree-selection").unwrap();
    for x in [220.0, 15.0, 60.0, 300.0] {
        cx.simulate_mouse_move(
            point(px(x), selected.bottom() + px(10.0)),
            None,
            Modifiers::none(),
        );
        draw(cx);
        assert_eq!(cx.debug_bounds("tree-selection"), Some(selected));
    }
    tree.update(cx, |tree, cx| {
        tree.selected = Some(1);
        cx.notify();
    });
    draw(cx);
    assert!(cx.debug_bounds("tree-selection").unwrap().top() > selected.top());
}

#[gpui::test]
fn selection_uses_active_and_inactive_roles_and_preserves_tints(cx: &mut TestAppContext) {
    cx.update(|cx| {
        ui::init(cx, themes::ThemeKind::Dark);
        assert_eq!(row().selection_color(cx), None);
        assert_eq!(row().focused(true).selection_color(cx), None);
        assert_eq!(
            row().selected(true).selection_color(cx),
            Some(cx.theme().color(UiRole::SelectionInactive))
        );
        let active = cx.theme().color(UiRole::Selection);
        assert_eq!(
            row().selected(true).focused(true).selection_color(cx),
            Some(active)
        );
        let mut tinted = active;
        tinted.a *= 0.3;
        assert_eq!(
            row()
                .selected(true)
                .focused(true)
                .selection_opacity(0.3)
                .selection_color(cx),
            Some(tinted)
        );
    });
}
