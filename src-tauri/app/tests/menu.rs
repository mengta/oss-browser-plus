use app::menu::GROUPS;

#[test]
fn macos_menu_definition_has_three_groups() {
    assert_eq!(GROUPS.len(), 3);
    assert_eq!(GROUPS[0].title, "app");
    assert_eq!(GROUPS[0].items, &["about", "hide", "quit"]);
    assert_eq!(GROUPS[1].title, "edit");
    assert_eq!(GROUPS[1].items, &["undo", "copy", "paste"]);
    assert_eq!(GROUPS[2].title, "window");
    assert_eq!(GROUPS[2].items, &["minimize", "zoom"]);
}
