use bevy_egui::egui::Color32;

use crate::ui::interface::{BORDER, MUTED};

use super::WALL_DANGER;

pub(crate) enum PurchaseBlocker {
    NotNeeded(&'static str),
    Research(String),
    Resources(String),
    Limit(&'static str),
    Unavailable(&'static str),
}

pub(crate) struct BlockedStyle {
    pub fill: Color32,
    pub border: Color32,
    pub text: Color32,
}

impl PurchaseBlocker {
    pub fn reason(&self) -> &str {
        match self {
            Self::NotNeeded(reason) | Self::Limit(reason) | Self::Unavailable(reason) => reason,
            Self::Research(reason) | Self::Resources(reason) => reason,
        }
    }

    pub fn style(&self) -> BlockedStyle {
        let (fill, border, text) = match self {
            Self::NotNeeded(_) => (
                Color32::from_rgb(28, 34, 31),
                BORDER.gamma_multiply(0.65),
                MUTED,
            ),
            Self::Research(_) => (
                Color32::from_rgb(41, 34, 25),
                Color32::from_rgb(120, 92, 54),
                Color32::from_rgb(225, 180, 119),
            ),
            Self::Resources(_) => (
                Color32::from_rgb(48, 34, 31),
                Color32::from_rgb(119, 70, 61),
                WALL_DANGER,
            ),
            Self::Limit(_) => (
                Color32::from_rgb(30, 37, 46),
                Color32::from_rgb(66, 89, 113),
                Color32::from_rgb(156, 196, 223),
            ),
            Self::Unavailable(_) => (Color32::from_rgb(30, 32, 29), BORDER, MUTED),
        };
        BlockedStyle { fill, border, text }
    }
}
