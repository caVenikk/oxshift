//! The Windows menu row uses the same command model and popup component as
//! the system menu. The native frame only knows painted hit-test rectangles.

#[cfg(windows)]
use std::{
    cell::{OnceCell, RefCell},
    rc::Rc,
};

#[cfg(windows)]
use gpui::Bounds;
use gpui::{
    AnyElement, App, Context, DismissEvent, Entity, Pixels, Point, Subscription, Window, point, px,
};
use serde_json::{Value as Json, json};
use ui::menu::{ContextMenu, MenuItem, RootNavigation};

use super::Workbench;
use crate::main_menu::{self, MenuSpec, Open};

pub(crate) const HEIGHT: f32 = 40.0;

pub(crate) fn height() -> Pixels {
    px(if cfg!(windows) { HEIGHT } else { 0.0 })
}

#[derive(Default)]
pub(super) struct MenuBar {
    #[cfg(windows)]
    anchors: Rc<RefCell<Vec<HeadingAnchor>>>,
    #[cfg(windows)]
    caption_font: OnceCell<&'static str>,
    open: Option<OpenMenu>,
}

#[cfg(windows)]
struct HeadingAnchor {
    title: String,
    bounds: Bounds<Pixels>,
}

struct OpenMenu {
    title: String,
    menu: Entity<ContextMenu>,
    position: Point<Pixels>,
    _subscription: Subscription,
    _navigation_subscription: Subscription,
}

impl Workbench {
    fn window_menus(&self, cx: &App) -> Vec<main_menu::Menu> {
        let own = self.project_root(cx);
        main_menu::model(&MenuSpec {
            product: self.product.name.to_owned(),
            macos: false,
            recent: crate::recent_projects::list(cx)
                .projects()
                .iter()
                .filter(|project| Some(&project.path) != own.as_ref())
                .map(|project| (project.name.clone(), project.path.clone()))
                .collect(),
        })
    }

    pub(super) fn open_main_menu(
        &mut self,
        action: &Open,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = action.menu.as_deref().unwrap_or("File");
        let menus = self.window_menus(cx);
        if title != "*" && !menus.iter().any(|menu| menu.title.as_ref() == title) {
            return;
        }
        // Dismiss before rebuilding, so availability and shortcuts are
        // resolved against the original focus, not against the old popup.
        if let Some(old) = self.menu_bar.open.take() {
            old.menu.update(cx, |menu, cx| menu.dismiss(window, cx));
        }
        let items = if title == "*" {
            menus
                .iter()
                .map(|menu| {
                    MenuItem::submenu(
                        menu.title.clone(),
                        main_menu::popup_rows(&menu.rows, window, cx),
                    )
                })
                .collect()
        } else {
            main_menu::popup_rows(
                &menus
                    .iter()
                    .find(|menu| menu.title.as_ref() == title)
                    .unwrap()
                    .rows,
                window,
                cx,
            )
        };
        #[cfg(windows)]
        let position = self
            .menu_bar
            .anchors
            .borrow()
            .iter()
            .find(|anchor| anchor.title == title || anchor.title == "*")
            .map(|anchor| point(anchor.bounds.left(), anchor.bounds.bottom()))
            .unwrap_or_else(|| point(px(40.0), px(HEIGHT)));
        #[cfg(not(windows))]
        let position = point(px(40.0), px(HEIGHT));
        let menu = ContextMenu::build(items, window, cx);
        menu.update(cx, |menu, cx| menu.select_first(cx));
        let subscription = cx.subscribe(&menu, |this, menu, _: &DismissEvent, cx| {
            if this
                .menu_bar
                .open
                .as_ref()
                .is_some_and(|open| open.menu.entity_id() == menu.entity_id())
            {
                this.menu_bar.open = None;
                cx.notify();
            }
        });
        let navigation_subscription = cx.subscribe_in(
            &menu,
            window,
            |this, menu, direction: &RootNavigation, window, cx| {
                if this
                    .menu_bar
                    .open
                    .as_ref()
                    .is_some_and(|open| open.menu.entity_id() == menu.entity_id())
                {
                    this.navigate_main_menu(*direction, window, cx);
                }
            },
        );
        self.menu_bar.open = Some(OpenMenu {
            title: title.into(),
            menu,
            position,
            _subscription: subscription,
            _navigation_subscription: navigation_subscription,
        });
        // Keyboard opening starts at the first available row, as does mouse
        // opening; hover can select another row immediately.
        cx.notify();
    }

    fn navigate_main_menu(
        &mut self,
        direction: RootNavigation,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(open) = &self.menu_bar.open else {
            return;
        };
        if open.title == "*" {
            return;
        }
        let menus = self.window_menus(cx);
        let Some(index) = menus
            .iter()
            .position(|menu| menu.title.as_ref() == open.title)
        else {
            return;
        };
        let index = if matches!(direction, RootNavigation::Previous) {
            (index + menus.len() - 1) % menus.len()
        } else {
            (index + 1) % menus.len()
        };
        window.dispatch_action(
            Box::new(Open {
                menu: Some(menus[index].title.to_string()),
            }),
            cx,
        );
    }

    pub(super) fn main_menu_popup_json(&self, cx: &App) -> Json {
        self.menu_bar
            .open
            .as_ref()
            .map(|open| {
                json!({
                    "title": open.title, "popup": open.menu.read(cx).state_json(),
                })
            })
            .unwrap_or(Json::Null)
    }

    pub(super) fn render_main_menu_popup(&self, window: &Window) -> Option<AnyElement> {
        self.menu_bar.open.as_ref().map(|open| {
            ui::menu::overlay_below(
                &open.menu,
                open.position,
                gpui::Corner::TopLeft,
                height(),
                window,
            )
        })
    }

    #[cfg(not(windows))]
    pub(super) fn render_windows_chrome(
        &self,
        _: &Window,
        _: &mut Context<Self>,
    ) -> Option<AnyElement> {
        None
    }

    #[cfg(windows)]
    pub(super) fn render_windows_chrome(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        use crate::windows_frame as native;
        use gpui::{FontWeight, MouseButton, canvas, div, prelude::*};
        use themes::UiRole;
        use ui::{
            icons::{Icon, IconName},
            theme::ThemeExt,
        };
        const BUTTON: f32 = 46.0;
        let caption_font = *self
            .menu_bar
            .caption_font
            .get_or_init(|| native::caption_font(&cx.text_system().all_font_names()));
        let menus = self.window_menus(cx);
        let theme = cx.theme();
        let measure = crate::main_toolbar::Measure::new(window, theme.ui_family(), theme.ui_size());
        let widths: Vec<_> = menus
            .iter()
            .map(|menu| {
                measure
                    .text(
                        &menu.title,
                        FontWeight::NORMAL,
                        crate::main_toolbar::Cut::End,
                    )
                    .width()
                    + 16.0
            })
            .collect();
        let compact = widths.iter().sum::<f32>() + 40.0 + 3.0 * BUTTON + 32.0
            > f32::from(window.viewport_size().width);
        self.menu_bar.anchors.borrow_mut().clear();
        native::begin_frame(window);
        let headings: Vec<_> = if compact {
            vec![("*".to_owned(), "Menu".to_owned(), 64.0)]
        } else {
            menus
                .iter()
                .zip(widths)
                .map(|(menu, width)| (menu.title.to_string(), menu.title.to_string(), width))
                .collect()
        };
        let mut row = div()
            .id("windows-caption")
            .debug_selector(|| "windows-caption".into())
            .relative()
            .flex()
            .flex_row()
            .items_center()
            .flex_none()
            .h(px(HEIGHT))
            .w_full()
            .when_some(
                self.frame_part_background(UiRole::Toolbar, cx),
                |row, background| row.bg(background),
            )
            .children(self.toolbar_project_color(px(HEIGHT), "caption-project-color", cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_none()
                    .w(px(40.0))
                    .h_full()
                    .child(
                        div()
                            .size(px(20.0))
                            .rounded(px(20.0 * 0.23))
                            .overflow_hidden()
                            .child(
                                Icon::new(
                                    self.product
                                        .caption_icon
                                        .map(|icon| IconName(icon.name))
                                        .unwrap_or(IconName::FILE_TEXT),
                                )
                                .size(px(20.0)),
                            ),
                    ),
            );
        for (title, label, width) in headings {
            let anchor = self.menu_bar.anchors.clone();
            let anchor_title = title.clone();
            let click_title = title.clone();
            let hover_title = title.clone();
            let active = self
                .menu_bar
                .open
                .as_ref()
                .is_some_and(|open| open.title == title || compact);
            row = row.child(
                div()
                    .id(gpui::SharedString::from(format!("main-menu-{title}")))
                    .debug_selector({
                        let title = title.clone();
                        move || format!("main-menu-{title}")
                    })
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_none()
                    .w(px(width))
                    .h_full()
                    .when(active, |d| d.bg(cx.theme().color(UiRole::Hover)))
                    .hover(|style| style.bg(cx.theme().color(UiRole::Hover)))
                    .child(label)
                    .child(
                        canvas(
                            move |bounds, _, _| {
                                anchor.borrow_mut().push(HeadingAnchor {
                                    title: anchor_title.clone(),
                                    bounds,
                                })
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .size_full(),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            if this
                                .menu_bar
                                .open
                                .as_ref()
                                .is_some_and(|open| open.title == click_title)
                            {
                                if let Some(open) = this.menu_bar.open.take() {
                                    open.menu.update(cx, |menu, cx| menu.dismiss(window, cx));
                                    cx.notify();
                                }
                            } else {
                                window.dispatch_action(
                                    Box::new(Open {
                                        menu: Some(click_title.clone()),
                                    }),
                                    cx,
                                );
                            }
                            cx.stop_propagation();
                        }),
                    )
                    .on_mouse_move(cx.listener(move |this, _, window, cx| {
                        if this
                            .menu_bar
                            .open
                            .as_ref()
                            .is_some_and(|open| open.title != hover_title)
                        {
                            window.dispatch_action(
                                Box::new(Open {
                                    menu: Some(hover_title.clone()),
                                }),
                                cx,
                            );
                        }
                    })),
            );
        }
        row = row.child(
            div().relative().flex_1().h_full().child(
                canvas(
                    |bounds, window, _| native::region(window, bounds, native::CAPTION),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            ),
        );
        for (id, hit) in [
            ("caption-minimize", native::MINIMIZE),
            ("caption-maximize", native::MAXIMIZE),
            ("caption-close", native::CLOSE),
        ] {
            // The OS supplies the glyph outlines. Do not synthesize caption
            // icons from application SVGs or overlapping border rectangles.
            let pressed = native::pressed(window, hit);
            let glyph = div()
                .font_family(caption_font)
                .font_weight(FontWeight::NORMAL)
                .text_size(px(10.0))
                .line_height(px(10.0))
                .child(native::caption_glyph(hit, native::maximized(window)));
            let ink = theme.color(if window.is_window_active() {
                UiRole::Text
            } else {
                UiRole::TextDisabled
            });
            row = row.child(
                div()
                    .id(id)
                    .debug_selector(move || id.into())
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(ink)
                    .on_mouse_move(cx.listener(|_, _, window, _| window.refresh()))
                    .hover(|style| {
                        if hit == native::CLOSE {
                            style
                                .bg(gpui::rgb(if pressed { 0xa62317 } else { 0xc42b1c }))
                                .text_color(gpui::rgb(0xffffff))
                        } else {
                            style.bg(theme.color(UiRole::Hover)).text_color(theme.color(
                                if pressed {
                                    UiRole::TextDisabled
                                } else {
                                    UiRole::Text
                                },
                            ))
                        }
                    })
                    .flex_none()
                    .w(px(BUTTON))
                    .h_full()
                    .child(glyph)
                    .child(
                        canvas(
                            move |bounds, window, _| native::region(window, bounds, hit),
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .size_full(),
                    ),
            );
        }
        Some(row.into_any_element())
    }
}
