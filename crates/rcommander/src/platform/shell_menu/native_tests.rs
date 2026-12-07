use super::*;

#[test]
fn file_service_responder_registers_compatible_appkit_selectors() {
    use objc2::ClassType;
    let class = FileResponder::class();
    assert!(
        class
            .instance_method(sel!(validRequestorForSendType:returnType:))
            .is_some()
    );
    assert!(
        class
            .instance_method(sel!(writeSelectionToPasteboard:types:))
            .is_some()
    );
    assert!(
        class
            .instance_method(sel!(chooseFileContextItem:))
            .is_some()
    );
}

#[test]
fn command_and_control_keep_distinct_native_menu_modifiers() {
    let (key, cmd) = equivalent(&"Meta+C".parse().expect("Cmd+C")).expect("shortcut");
    assert_eq!(key, "c");
    assert_eq!(cmd, NSEventModifierFlags::Command);
    let (_, ctrl) = equivalent(&"Ctrl+C".parse().expect("Ctrl+C")).expect("shortcut");
    assert_eq!(ctrl, NSEventModifierFlags::Control);
    let (key, flags) = equivalent(&"Shift+F6".parse().expect("Shift+F6")).expect("shortcut");
    assert_eq!(key, "\u{f709}");
    assert_eq!(flags, NSEventModifierFlags::Shift);
}

#[test]
fn native_menu_activation_and_navigation_cannot_be_command_equivalents() {
    for key in [
        "Enter",
        "Space",
        "Escape",
        "ArrowUp",
        "ArrowDown",
        "ArrowLeft",
        "ArrowRight",
        "Home",
        "End",
        "PageUp",
        "PageDown",
    ] {
        assert!(
            equivalent(&key.parse().expect("menu key")).is_none(),
            "{key}"
        );
    }
    // Properties retains its modified Return shortcut; only plain menu keys are reserved.
    let (key, flags) = equivalent(&"Alt+Enter".parse().expect("Properties")).expect("shortcut");
    assert_eq!(key, "\r");
    assert_eq!(flags, NSEventModifierFlags::Option);
    assert!(equivalent(&"F4".parse().expect("Edit")).is_some());
}

#[test]
fn keyboard_menu_anchor_uses_content_coordinates_at_any_retina_scale() {
    let bounds = NSRect::new(NSPoint::new(5.0, 10.0), NSSize::new(800.0, 600.0));
    assert_eq!(
        window_point(100.0, 150.0, bounds, true),
        NSPoint::new(105.0, 160.0)
    );
    assert_eq!(
        window_point(100.0, 150.0, bounds, false),
        NSPoint::new(105.0, 460.0)
    );
}
