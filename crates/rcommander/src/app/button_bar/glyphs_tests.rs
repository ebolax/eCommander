use super::*;

#[test]
fn default_thumbnail_button_has_a_collection_glyph() {
    let spec = rc_engine::button_bars::default_spec();
    let button = spec.items[4].button().expect("thumbnail button");
    let symbol = glyph_of("rc-symbol:image_multiple").expect("bundled symbol");
    assert_eq!(collection_among(button, &[]), Some(symbol));
}

#[test]
fn default_selection_buttons_have_glyphs() {
    let spec = rc_engine::button_bars::default_spec();
    for item in &spec.items[6..11] {
        let button = item.button().expect("selection button");
        assert!(of(button).is_some() || collection_among(button, &[]).is_some());
    }
}
