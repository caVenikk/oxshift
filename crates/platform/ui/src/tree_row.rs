//! Standard tree rows: selection owns the highlight; pointer tracking is
//! reserved for interactions such as clipped-label expansion.

use crate::expandable::{RowFrame, RowPlace};
use crate::theme::ThemeExt as _;
use gpui::{App, Div, Hsla, InteractiveElement as _, ParentElement as _, Styled as _, div};
use themes::{Metric, UiRole};

/// Shared row rendering for trees. Unselected rows keep their normal
/// background, including while hovered. Lists and menus have separate styles.
pub struct TreeRow {
    frame: RowFrame,
    place: RowPlace,
    selected: bool,
    focused: bool,
    selection_opacity: f32,
}

impl TreeRow {
    pub fn new(frame: RowFrame, place: RowPlace) -> Self {
        Self {
            frame,
            place,
            selected: false,
            focused: false,
            selection_opacity: 1.0,
        }
    }
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }
    /// Allows a row's normal tint to remain visible through its selection.
    pub fn selection_opacity(mut self, opacity: f32) -> Self {
        self.selection_opacity = opacity;
        self
    }
    pub fn selection_color(&self, cx: &App) -> Option<Hsla> {
        self.selected.then(|| {
            let mut color = cx.theme().color(if self.focused {
                UiRole::Selection
            } else {
                UiRole::SelectionInactive
            });
            color.a *= self.selection_opacity;
            color
        })
    }
    /// The caller adds content and event handlers. A normal row background
    /// may be set with `bg`; the selection remains a layer above it.
    pub fn render(self, cx: &App) -> Div {
        let expanded = self.place.is_rest();
        let highlight = self.selection_color(cx).map(|color| {
            self.frame
                .highlight(expanded)
                .layer(cx.theme().metric(Metric::CornerRadius))
                .bg(color)
                .debug_selector(move || {
                    if expanded {
                        "tree-selection-rest"
                    } else {
                        "tree-selection"
                    }
                    .into()
                })
        });
        div()
            .relative()
            .w_full()
            .h(cx.theme().metric(Metric::RowHeight))
            .overflow_hidden()
            .children(highlight)
            .children(self.place.width_spacer())
    }
}

#[cfg(test)]
mod tests;
