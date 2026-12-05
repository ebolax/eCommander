use super::*;

#[test]
#[allow(
    clippy::assertions_on_constants,
    reason = "guard against Cargo feature unification restoring web-colors"
)]
fn native_gpu_text_uses_gamma_correct_blending() {
    // Cargo unifies dependency features: re-enabling iced's defaults elsewhere silently restores
    // web-colors and the thin dark-background text the owner's reference exposed.
    assert!(iced::advanced::graphics::color::GAMMA_CORRECTION);
}

#[test]
fn rendering_choices_preserve_explicit_emphasis() {
    let regular = Typography::from_settings("regular", "auto");
    assert_eq!(regular.font(Font::DEFAULT).weight, Weight::Normal);
    assert_eq!(regular.shaping, Shaping::Auto);
    let medium = Typography::from_settings("medium", "advanced");
    assert_eq!(medium.font(Font::DEFAULT).weight, Weight::Medium);
    assert_eq!(medium.shaping, Shaping::Advanced);
    let strong = Font {
        weight: Weight::Bold,
        ..Font::DEFAULT
    };
    assert_eq!(medium.font(strong), strong);
    assert_eq!(
        medium.font(crate::theme::icon::FONT),
        crate::theme::icon::FONT
    );
    assert_eq!(
        medium.font(crate::theme::symbols::FONT),
        crate::theme::symbols::FONT
    );
    assert_eq!(
        Typography::from_settings("semibold", "advanced")
            .font(Font::DEFAULT)
            .weight,
        Weight::Semibold
    );
}

#[test]
fn invalid_or_missing_values_use_the_readable_defaults() {
    assert_eq!(Typography::from_settings("", ""), Typography::DEFAULT);
    assert_eq!(
        Typography::from_settings("invalid", "invalid"),
        Typography::DEFAULT
    );
}
