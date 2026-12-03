use app::commands::window::{next_maximized, EVENT_MAXIMIZED_CHANGED, REGISTERED_COMMANDS};
use bridge::COMMANDS;

#[test]
fn toggling_flips_maximized_state() {
    assert!(next_maximized(false));
    assert!(!next_maximized(true));
}

#[test]
fn event_name_matches_renderer_contract() {
    assert_eq!(EVENT_MAXIMIZED_CHANGED, "window:maximized-changed");
}

#[test]
fn window_commands_are_registered_in_generated_registry() {
    let known: Vec<&str> = COMMANDS.iter().map(|spec| spec.command).collect();
    assert_eq!(REGISTERED_COMMANDS.len(), 4);
    for command in REGISTERED_COMMANDS {
        assert!(known.contains(command), "未在生成器注册表中找到 {command}");
        let spec = COMMANDS
            .iter()
            .find(|spec| spec.command == *command)
            .unwrap();
        assert!(spec.domain == "system");
        assert!(!spec.sync);
    }
}
