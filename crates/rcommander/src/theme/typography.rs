//! Character placement and stroke weight for shared labels and file lists. Antialiasing is
//! already provided by Iced; MSAA affects triangles and is not a font-smoothing control.

use iced::{Font, font::Weight, widget::text::Shaping};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Typography {
    pub weight: Weight,
    pub shaping: Shaping,
}

impl Typography {
    // Match the reference app's regular face; perceived stroke coverage belongs to the renderer's
    // gamma-correct blending, rather than substituting a heavier font (owner's reference).
    pub const DEFAULT: Self = Self {
        weight: Weight::Normal,
        shaping: Shaping::Advanced,
    };

    pub fn from_settings(weight: &str, shaping: &str) -> Self {
        Self {
            weight: match weight {
                "regular" => Weight::Normal,
                "medium" => Weight::Medium,
                "semibold" => Weight::Semibold,
                _ => Self::DEFAULT.weight,
            },
            shaping: match shaping {
                "auto" => Shaping::Auto,
                _ => Self::DEFAULT.shaping,
            },
        }
    }

    /// Preserve explicit emphasis and icon faces; only a regular text face gets this weight.
    pub fn font(self, font: Font) -> Font {
        if [super::icon::FONT.family, super::symbols::FONT.family].contains(&font.family) {
            return font;
        }
        Font {
            weight: if font.weight == Weight::Normal {
                self.weight
            } else {
                font.weight
            },
            ..font
        }
    }
}

pub fn current() -> Typography {
    super::fonts::fonts().typography
}

#[cfg(test)]
#[path = "typography_tests.rs"]
mod tests;
