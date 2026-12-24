//! Fixed Reader choices shared by page layout, the toolbar and the preferences journal.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reading {
    pub theme: Theme,
    pub face: Typeface,
    pub size: Size,
    pub spacing: Spacing,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    #[default]
    Paper,
    Sand,
    Mist,
    Ink,
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub paper: u32,
    pub text: u32,
    pub accent: u32,
    pub muted: u32,
}

impl Theme {
    pub const ALL: [(Self, &'static str); 4] = [
        (Self::Paper, "Paper"),
        (Self::Sand, "Sand"),
        (Self::Mist, "Mist"),
        (Self::Ink, "Ink"),
    ];
    pub fn palette(self) -> Palette {
        let (paper, text, accent, muted) = match self {
            Self::Paper => (0xfff8f6ef, 0xff26232a, 0xff603bb9, 0xff696271),
            Self::Sand => (0xfff1e1c8, 0xff3c2e27, 0xff76428a, 0xff725843),
            Self::Mist => (0xffeae8f5, 0xff282537, 0xff5636be, 0xff605a78),
            Self::Ink => (0xff1a1921, 0xffe9e6ef, 0xffbda5ff, 0xffb8b3c7),
        };
        Palette {
            paper,
            text,
            accent,
            muted,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Typeface {
    #[default]
    Serif,
    Inter,
    Go,
}
impl Typeface {
    pub fn fonts(self) -> engine::violet::Fonts {
        use engine::violet::Fonts;
        match self {
            Self::Serif => Fonts::source_serif(),
            Self::Inter => Fonts::faceplate(),
            Self::Go => Fonts::regular_and_bold(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Size {
    Small,
    Compact,
    #[default]
    Regular,
    Large,
    Largest,
}
impl Size {
    pub const ALL: [Self; 5] = [
        Self::Small,
        Self::Compact,
        Self::Regular,
        Self::Large,
        Self::Largest,
    ];
    pub fn px(self) -> u8 {
        match self {
            Self::Small => 16,
            Self::Compact => 18,
            Self::Regular => 20,
            Self::Large => 23,
            Self::Largest => 26,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Spacing {
    Tight,
    #[default]
    Normal,
    Airy,
}
impl Spacing {
    pub fn line_height(self) -> &'static str {
        match self {
            // Violet adds leading to each face's own ascent and descent.
            Self::Tight => "1.14",
            Self::Normal => "1.36",
            Self::Airy => "1.6",
        }
    }
}
