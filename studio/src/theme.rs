use gpui::{Hsla, Rgba, rgb};

/// All 10 official `amayo.me` brand palettes (`DESIGN.md` & `src/routes/layout.css`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
pub enum ThemeId {
    #[default]
    AmayoPrism,
    NoguchiBlack,
    VioletDusk,
    Sunset,
    Marple,
    PeonyBlush,
    Raspberry,
    CyberEmerald,
    OceanAbyss,
    SolarAmber,
}

impl ThemeId {
    pub const ALL: [Self; 10] = [
        Self::AmayoPrism,
        Self::NoguchiBlack,
        Self::VioletDusk,
        Self::Sunset,
        Self::Marple,
        Self::PeonyBlush,
        Self::Raspberry,
        Self::CyberEmerald,
        Self::OceanAbyss,
        Self::SolarAmber,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::AmayoPrism => "Amayo Prism",
            Self::NoguchiBlack => "Noguchi Black",
            Self::VioletDusk => "Violet Dusk",
            Self::Sunset => "Sunset",
            Self::Marple => "Marple",
            Self::PeonyBlush => "Peony Blush",
            Self::Raspberry => "Raspberry",
            Self::CyberEmerald => "Cyber Emerald",
            Self::OceanAbyss => "Ocean Abyss",
            Self::SolarAmber => "Solar Amber",
        }
    }

    #[must_use]
    pub fn palette(self) -> Palette {
        let (start, middle, end) = match self {
            Self::AmayoPrism => (rgb(0x8886ff), rgb(0x8156e8), rgb(0x39dfcb)),
            Self::NoguchiBlack => (rgb(0xa1aaba), rgb(0x617590), rgb(0xeae4dc)),
            Self::VioletDusk => (rgb(0xc08ae9), rgb(0xa15b94), rgb(0xf7c789)),
            Self::Sunset => (rgb(0xfa885b), rgb(0xe05370), rgb(0xf7c658)),
            Self::Marple => (rgb(0xf56483), rgb(0xc84b66), rgb(0x80d2b6)),
            Self::PeonyBlush => (rgb(0xe794bf), rgb(0xb45695), rgb(0xfce4cd)),
            Self::Raspberry => (rgb(0xef6577), rgb(0xa63660), rgb(0xe1a3ff)),
            Self::CyberEmerald => (rgb(0x35cc9c), rgb(0x077c87), rgb(0xd7ee70)),
            Self::OceanAbyss => (rgb(0x5dadfa), rgb(0x4f5ed3), rgb(0x65ece5)),
            Self::SolarAmber => (rgb(0xedac4d), rgb(0xce6647), rgb(0xa9b4fa)),
        };

        let is_noguchi = matches!(self, Self::NoguchiBlack);
        let bg = if is_noguchi {
            rgb(0x0f131b)
        } else {
            rgb(0x08090d)
        };
        let surface_base = if is_noguchi {
            rgb(0x27262a)
        } else {
            rgb(0x0e1018)
        };
        let surface_sec = if is_noguchi {
            rgb(0x383b42)
        } else {
            rgb(0x171a28)
        };
        let overlay = if is_noguchi {
            rgb(0x18191e)
        } else {
            rgb(0x10121c)
        };

        let card = mix(surface_base, start, 0.06);
        let card_raised = mix(surface_sec, middle, 0.09);
        let card_hover = mix(surface_sec, start, 0.16);
        let field = mix(surface_sec, rgb(0x06070b), 0.30);
        let field_hover = mix(field, rgb(0xffffff), 0.06);
        let field_focus = mix(surface_sec, start, 0.18);

        Palette {
            start: start.into(),
            middle: middle.into(),
            end: end.into(),
            bg: bg.into(),
            navbar: Hsla::from(mix(overlay, middle, 0.05)).opacity(0.92),
            card: Hsla::from(card).opacity(0.92),
            card_raised: card_raised.into(),
            card_hover: card_hover.into(),
            overlay: overlay.into(),
            field: field.into(),
            field_hover: field_hover.into(),
            field_focus: field_focus.into(),
            text_primary: if is_noguchi {
                rgb(0xf1f3f5)
            } else {
                rgb(0xf8fafc)
            }
            .into(),
            text_secondary: if is_noguchi {
                rgb(0xb8bcc3)
            } else {
                rgb(0x94a3b8)
            }
            .into(),
            text_muted: if is_noguchi {
                rgb(0x7c828d)
            } else {
                rgb(0x64748b)
            }
            .into(),
            danger: rgb(0xf43f5e).into(),
            warning: rgb(0xf59e0b).into(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub start: Hsla,
    pub middle: Hsla,
    pub end: Hsla,
    pub bg: Hsla,
    pub navbar: Hsla,
    pub card: Hsla,
    pub card_raised: Hsla,
    pub card_hover: Hsla,
    pub overlay: Hsla,
    pub field: Hsla,
    pub field_hover: Hsla,
    pub field_focus: Hsla,
    pub text_primary: Hsla,
    pub text_secondary: Hsla,
    pub text_muted: Hsla,
    pub danger: Hsla,
    pub warning: Hsla,
}

#[must_use]
pub fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    Rgba {
        r: a.r * inv + b.r * t,
        g: a.g * inv + b.g * t,
        b: a.b * inv + b.b * t,
        a: a.a * inv + b.a * t,
    }
}

#[must_use]
pub fn mix_hsla(a: Hsla, b: Hsla, t: f32) -> Hsla {
    mix(a.to_rgb(), b.to_rgb(), t).into()
}
