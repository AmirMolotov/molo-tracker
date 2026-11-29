use rune::Color;

use crate::store::Appearance;

#[derive(Clone, Copy)]
pub(super) struct Swatch(pub(super) u32, pub(super) u32);

pub(super) const BASE: Swatch = Swatch(0xe9ebe5, 0x151c18);
pub(super) const SURFACE: Swatch = Swatch(0xf7f8f3, 0x202a24);
pub(super) const LINE: Swatch = Swatch(0xd4d9ce, 0x394b40);
pub(super) const INPUT_LINE: Swatch = Swatch(0xaab8aa, 0x657b6b);
pub(super) const INK: Swatch = Swatch(0x192920, 0xeff5ee);
pub(super) const MUTED: Swatch = Swatch(0x4e6155, 0xb3c5b7);
pub(super) const FOREST: Swatch = Swatch(0x193d30, 0x284b3b);
pub(super) const ACCENT: Swatch = Swatch(0x193d30, 0xa7d3a8);
pub(super) const FOREST_HOVER: Swatch = Swatch(0x2b5543, 0x365b47);
pub(super) const BUTTON_HOVER: Swatch = Swatch(0xe0e9da, 0x2d3c33);
pub(super) const SELECTED: Swatch = Swatch(0xddebd6, 0x30483a);
pub(super) const SELECTED_HOVER: Swatch = Swatch(0xcfe2c9, 0x3b5545);
pub(super) const HIGHLIGHT: Swatch = Swatch(0xc1daa9, 0x42664c);
pub(super) const LIME: Swatch = Swatch(0xdcf5a0, 0xdcf5a0);
pub(super) const PALE: Swatch = Swatch(0xbfd1c1, 0xc3d9c8);
pub(super) const PAPER: Swatch = Swatch(0xf3f7ec, 0xf3f7ec);
pub(super) const FEATURE_LINE: Swatch = Swatch(0x477056, 0x537860);
pub(super) const DRAG_LINE: Swatch = Swatch(0x52735d, 0x689577);
pub(super) const DANGER_INK: Swatch = Swatch(0x902626, 0xffb8ac);
pub(super) const DANGER_BASE: Swatch = Swatch(0xf9ece8, 0x3b2727);
pub(super) const DANGER_LINE: Swatch = Swatch(0xe3b0a9, 0x87544e);
pub(super) const DANGER_HOVER: Swatch = Swatch(0xf3d9d4, 0x553330);
pub(super) const DANGER_ACTIVE: Swatch = Swatch(0xa12b2b, 0x973d37);
pub(super) const DANGER_ACTIVE_HOVER: Swatch = Swatch(0x852121, 0xa84740);
pub(super) const WHITE: Swatch = Swatch(0xffffff, 0xffffff);

impl Appearance {
    pub(super) fn rgb(self, swatch: Swatch) -> u32 {
        match self {
            Self::Light => swatch.0,
            Self::Dark => swatch.1,
        }
    }

    pub(super) fn color(self, swatch: Swatch) -> Color {
        let rgb = self.rgb(swatch);
        let channel = |shift: u32| rune::theme::srgb_decode(((rgb >> shift) & 255) as f32 / 255.0);
        Color {
            r: channel(16),
            g: channel(8),
            b: channel(0),
            a: 1.0,
        }
    }
}
