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

#[test]
fn default_compare_directories_button_uses_the_branch_compare_glyph() {
    let index = rc_engine::button_bars::DEFAULT_ROWS
        .iter()
        .position(|row| *row == Some("compare.select_differences"))
        .unwrap();
    let spec = rc_engine::button_bars::default_spec();
    assert_eq!(of(spec.items[index].button().unwrap()), Some(Icon::Compare));
    assert_eq!(of_row("cm_comparedirs"), Some(Icon::Compare));
}
