use super::*;

#[test]
fn srgb_components_round_and_clamp_to_hex_channel_values() {
    for byte in 0..=255u8 {
        assert_eq!(component(f64::from(byte) / 255.0), byte);
    }
    assert_eq!(component(-0.1), 0);
    assert_eq!(component(1.1), 255);
    assert_eq!(component(0.5), 128);
}

#[test]
fn native_picker_registers_accept_cancel_and_window_close_callbacks() {
    use objc2::ClassType;
    for selector in [
        sel!(acceptColour:),
        sel!(cancelColour:),
        sel!(windowShouldClose:),
    ] {
        assert!(PickerTarget::class().instance_method(selector).is_some());
    }
}
