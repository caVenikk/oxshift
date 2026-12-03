pub(super) const FILE: &str = "main-menu";

#[cfg(windows)]
#[gpui::test]
fn every_windows_binding_works(cx: &mut gpui::TestAppContext) {
    super::check_area(cx, workbench::keymap::DEFAULT,
        include_str!("../../../keymaps/default/main-menu.toml"), |h, binding| {
            h.reset();
            h.press(&binding.keys);
            let state = h.state();
            let title = binding.args.as_ref().and_then(|args| args.get("menu")).and_then(serde_json::Value::as_str).unwrap_or("File");
            assert_eq!(state["main_menu_popup"]["title"], title);
            h.invoke("menu.cancel", serde_json::Value::Null);
            assert!(h.state()["main_menu_popup"].is_null());
            true
        });
}

#[test]
fn menus_do_not_add_bindings_to_other_platforms() {
    assert!(workbench::keymap::Keymap::parse(include_str!("../../../keymaps/macos/main-menu.toml")).unwrap().bindings.is_empty());
    let map = workbench::keymap::Keymap::parse(include_str!("../../../keymaps/default/main-menu.toml")).unwrap();
    assert!(map.bindings.iter().all(|binding| binding.context.as_deref() == Some("WindowsFrame")));
}
