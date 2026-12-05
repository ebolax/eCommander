use super::*;

#[test]
fn native_coordinates_match_iced_for_both_view_orientations() {
    let bounds = NSRect::new(NSPoint::new(10.0, 20.0), NSSize::new(800.0, 600.0));
    let flipped = normalized(NSPoint::new(610.0, 170.0), bounds, true, true).expect("bounds");
    let unflipped = normalized(NSPoint::new(610.0, 470.0), bounds, false, true).expect("bounds");
    assert_eq!(flipped, unflipped);
    assert_eq!(
        flipped,
        Pointer {
            across: 0.75,
            down: 0.25,
            shift: true
        }
    );
}

#[test]
fn pointer_outside_the_view_stays_outside_and_empty_views_are_refused() {
    let bounds = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(800.0, 600.0));
    let pointer = normalized(NSPoint::new(-80.0, 660.0), bounds, true, false).expect("bounds");
    assert!(pointer.across < 0.0 && pointer.down > 1.0);
    assert!(!pointer.shift);
    assert!(normalized(NSPoint::new(0.0, 0.0), NSRect::ZERO, false, false).is_none());
}
