#[test]
fn appkit_loads_the_embedded_alert_at_half_volume() {
    objc2::rc::autoreleasepool(|_| {
        let sound = super::load_alert().expect("embedded queue alert");
        assert!((sound.volume() - 0.5).abs() < f32::EPSILON);
    });
}
