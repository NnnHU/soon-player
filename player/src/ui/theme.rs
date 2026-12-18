use std::sync::Arc;

use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId, TextStyle};
use serde::{Deserialize, Serialize};

const CJK_FONT: &[u8] = include_bytes!("../../assets/fonts/DroidSansFallbackFull.ttf");

/// Traditional Chinese ink-wash (水墨国风) color palettes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum InkTheme {
    /// 松烟墨（暗·默认）：深墨底、淡墨远山、朱砂印红
    #[default]
    Songyan,
    /// 青绿山水（暗）：黛蓝墨底、石青石绿层峦、鎏金细点
    Qinglv,
    /// 宣纸淡墨（亮）：暖白熟宣、五色水墨山影、印泥朱红
    Xuanzhi,
    /// 胭脂夜雨（暗）：玄紫墨底、烟黛远峦、胭脂梅红
    Yanzhi,
    /// 月白瓷青（亮）：汝窑月白、青花墨蓝山影、淡赭印红
    Yuebai,
}

impl InkTheme {
    pub const ALL: [Self; 5] = [
        Self::Songyan,
        Self::Qinglv,
        Self::Xuanzhi,
        Self::Yanzhi,
        Self::Yuebai,
    ];

    pub fn palette(self) -> ThemePalette {
        match self {
            Self::Songyan => ThemePalette {
                is_light: false,
                bg_top: Color32::from_rgb(26, 29, 32),
                bg_bottom: Color32::from_rgb(15, 17, 20),
                moon: Color32::from_rgba_unmultiplied(228, 222, 208, 20),
                mountain_far: Color32::from_rgb(38, 43, 48),
                mountain_mid: Color32::from_rgb(28, 32, 37),
                mountain_near: Color32::from_rgb(20, 23, 27),
                mist: Color32::from_rgba_unmultiplied(195, 200, 205, 22),
                water_line: Color32::from_rgba_unmultiplied(185, 190, 195, 28),
                accent: Color32::from_rgb(198, 62, 48),
                accent_text: Color32::from_rgb(248, 243, 232),
                ink_primary: Color32::from_rgb(232, 226, 214),
                ink_muted: Color32::from_rgb(168, 162, 150),
                bar_fill: Color32::from_rgba_unmultiplied(18, 20, 23, 218),
                titlebar_fill: Color32::from_rgba_unmultiplied(16, 18, 21, 196),
                menu_fill: Color32::from_rgb(24, 26, 30),
                menu_stroke: Color32::from_rgb(66, 68, 74),
                panel_fill: Color32::from_rgb(18, 20, 22),
                window_fill: Color32::from_rgb(25, 27, 31),
                extreme_bg: Color32::from_rgb(12, 14, 16),
                faint_bg: Color32::from_rgb(32, 35, 40),
                widget_inactive: Color32::from_rgb(35, 38, 44),
                widget_weak: Color32::from_rgb(28, 30, 35),
                widget_hovered: Color32::from_rgb(50, 54, 62),
                widget_active: Color32::from_rgb(66, 70, 80),
                border_focused: Color32::from_rgb(218, 212, 200),
                border_unfocused: Color32::from_rgb(86, 88, 95),
                border_outer: Color32::from_black_alpha(220),
                notice_text: Color32::from_rgb(246, 214, 166),
            },
            Self::Qinglv => ThemePalette {
                is_light: false,
                bg_top: Color32::from_rgb(19, 32, 35),
                bg_bottom: Color32::from_rgb(11, 19, 22),
                moon: Color32::from_rgba_unmultiplied(212, 230, 222, 22),
                mountain_far: Color32::from_rgb(34, 62, 65),
                mountain_mid: Color32::from_rgb(25, 48, 52),
                mountain_near: Color32::from_rgb(17, 34, 38),
                mist: Color32::from_rgba_unmultiplied(150, 205, 198, 24),
                water_line: Color32::from_rgba_unmultiplied(136, 194, 188, 30),
                accent: Color32::from_rgb(202, 154, 78),
                accent_text: Color32::from_rgb(20, 24, 24),
                ink_primary: Color32::from_rgb(220, 234, 230),
                ink_muted: Color32::from_rgb(142, 174, 170),
                bar_fill: Color32::from_rgba_unmultiplied(14, 25, 28, 220),
                titlebar_fill: Color32::from_rgba_unmultiplied(12, 22, 25, 198),
                menu_fill: Color32::from_rgb(18, 31, 35),
                menu_stroke: Color32::from_rgb(56, 86, 90),
                panel_fill: Color32::from_rgb(14, 24, 27),
                window_fill: Color32::from_rgb(19, 32, 36),
                extreme_bg: Color32::from_rgb(9, 16, 19),
                faint_bg: Color32::from_rgb(26, 44, 48),
                widget_inactive: Color32::from_rgb(28, 48, 52),
                widget_weak: Color32::from_rgb(22, 38, 42),
                widget_hovered: Color32::from_rgb(42, 69, 74),
                widget_active: Color32::from_rgb(56, 88, 94),
                border_focused: Color32::from_rgb(175, 208, 202),
                border_unfocused: Color32::from_rgb(64, 90, 94),
                border_outer: Color32::from_black_alpha(220),
                notice_text: Color32::from_rgb(242, 214, 156),
            },
            Self::Xuanzhi => ThemePalette {
                is_light: true,
                bg_top: Color32::from_rgb(243, 237, 224),
                bg_bottom: Color32::from_rgb(226, 217, 198),
                moon: Color32::from_rgba_unmultiplied(255, 252, 244, 130),
                mountain_far: Color32::from_rgb(191, 183, 166),
                mountain_mid: Color32::from_rgb(152, 145, 130),
                mountain_near: Color32::from_rgb(108, 103, 93),
                mist: Color32::from_rgba_unmultiplied(247, 242, 232, 145),
                water_line: Color32::from_rgba_unmultiplied(92, 88, 80, 42),
                accent: Color32::from_rgb(184, 56, 43),
                accent_text: Color32::from_rgb(250, 245, 236),
                ink_primary: Color32::from_rgb(34, 33, 30),
                ink_muted: Color32::from_rgb(88, 83, 74),
                bar_fill: Color32::from_rgba_unmultiplied(242, 236, 223, 232),
                titlebar_fill: Color32::from_rgba_unmultiplied(238, 231, 216, 220),
                menu_fill: Color32::from_rgb(244, 238, 226),
                menu_stroke: Color32::from_rgb(178, 170, 154),
                panel_fill: Color32::from_rgb(240, 234, 220),
                window_fill: Color32::from_rgb(245, 240, 228),
                extreme_bg: Color32::from_rgb(224, 216, 198),
                faint_bg: Color32::from_rgb(232, 224, 208),
                widget_inactive: Color32::from_rgb(226, 218, 202),
                widget_weak: Color32::from_rgb(234, 227, 212),
                widget_hovered: Color32::from_rgb(212, 203, 185),
                widget_active: Color32::from_rgb(196, 186, 167),
                border_focused: Color32::from_rgb(76, 72, 65),
                border_unfocused: Color32::from_rgb(168, 160, 145),
                border_outer: Color32::from_rgba_unmultiplied(50, 46, 40, 140),
                notice_text: Color32::from_rgb(148, 38, 28),
            },
            Self::Yanzhi => ThemePalette {
                is_light: false,
                bg_top: Color32::from_rgb(31, 23, 28),
                bg_bottom: Color32::from_rgb(18, 13, 17),
                moon: Color32::from_rgba_unmultiplied(236, 214, 216, 20),
                mountain_far: Color32::from_rgb(56, 39, 48),
                mountain_mid: Color32::from_rgb(42, 29, 37),
                mountain_near: Color32::from_rgb(29, 20, 26),
                mist: Color32::from_rgba_unmultiplied(212, 174, 184, 22),
                water_line: Color32::from_rgba_unmultiplied(206, 168, 178, 28),
                accent: Color32::from_rgb(202, 74, 92),
                accent_text: Color32::from_rgb(250, 242, 242),
                ink_primary: Color32::from_rgb(238, 227, 224),
                ink_muted: Color32::from_rgb(178, 158, 164),
                bar_fill: Color32::from_rgba_unmultiplied(25, 18, 23, 220),
                titlebar_fill: Color32::from_rgba_unmultiplied(22, 16, 20, 198),
                menu_fill: Color32::from_rgb(31, 23, 28),
                menu_stroke: Color32::from_rgb(86, 62, 74),
                panel_fill: Color32::from_rgb(24, 18, 22),
                window_fill: Color32::from_rgb(32, 24, 29),
                extreme_bg: Color32::from_rgb(16, 11, 15),
                faint_bg: Color32::from_rgb(42, 31, 38),
                widget_inactive: Color32::from_rgb(46, 34, 42),
                widget_weak: Color32::from_rgb(36, 27, 33),
                widget_hovered: Color32::from_rgb(66, 48, 59),
                widget_active: Color32::from_rgb(84, 60, 74),
                border_focused: Color32::from_rgb(220, 196, 202),
                border_unfocused: Color32::from_rgb(98, 76, 86),
                border_outer: Color32::from_black_alpha(220),
                notice_text: Color32::from_rgb(246, 198, 206),
            },
            Self::Yuebai => ThemePalette {
                is_light: true,
                bg_top: Color32::from_rgb(234, 240, 240),
                bg_bottom: Color32::from_rgb(212, 224, 227),
                moon: Color32::from_rgba_unmultiplied(252, 255, 255, 145),
                mountain_far: Color32::from_rgb(172, 190, 198),
                mountain_mid: Color32::from_rgb(131, 154, 166),
                mountain_near: Color32::from_rgb(86, 111, 125),
                mist: Color32::from_rgba_unmultiplied(242, 248, 249, 150),
                water_line: Color32::from_rgba_unmultiplied(68, 92, 106, 44),
                accent: Color32::from_rgb(178, 82, 62),
                accent_text: Color32::from_rgb(248, 250, 250),
                ink_primary: Color32::from_rgb(27, 42, 54),
                ink_muted: Color32::from_rgb(74, 96, 110),
                bar_fill: Color32::from_rgba_unmultiplied(234, 241, 242, 232),
                titlebar_fill: Color32::from_rgba_unmultiplied(228, 236, 238, 220),
                menu_fill: Color32::from_rgb(236, 242, 243),
                menu_stroke: Color32::from_rgb(154, 174, 182),
                panel_fill: Color32::from_rgb(232, 239, 240),
                window_fill: Color32::from_rgb(238, 244, 245),
                extreme_bg: Color32::from_rgb(210, 222, 225),
                faint_bg: Color32::from_rgb(220, 230, 232),
                widget_inactive: Color32::from_rgb(214, 225, 228),
                widget_weak: Color32::from_rgb(224, 233, 235),
                widget_hovered: Color32::from_rgb(196, 211, 216),
                widget_active: Color32::from_rgb(178, 196, 203),
                border_focused: Color32::from_rgb(56, 80, 96),
                border_unfocused: Color32::from_rgb(144, 164, 174),
                border_outer: Color32::from_rgba_unmultiplied(36, 52, 64, 140),
                notice_text: Color32::from_rgb(144, 54, 38),
            },
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ThemePalette {
    pub is_light: bool,
    pub bg_top: Color32,
    pub bg_bottom: Color32,
    pub moon: Color32,
    pub mountain_far: Color32,
    pub mountain_mid: Color32,
    pub mountain_near: Color32,
    pub mist: Color32,
    pub water_line: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub ink_primary: Color32,
    pub ink_muted: Color32,
    pub bar_fill: Color32,
    pub titlebar_fill: Color32,
    pub menu_fill: Color32,
    pub menu_stroke: Color32,
    pub panel_fill: Color32,
    pub window_fill: Color32,
    pub extreme_bg: Color32,
    pub faint_bg: Color32,
    pub widget_inactive: Color32,
    pub widget_weak: Color32,
    pub widget_hovered: Color32,
    pub widget_active: Color32,
    pub border_focused: Color32,
    pub border_unfocused: Color32,
    pub border_outer: Color32,
    pub notice_text: Color32,
}

pub fn configure(ctx: &egui::Context, theme: InkTheme) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "cjk".to_owned(),
        Arc::new(FontData::from_static(CJK_FONT)),
    );
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        if let Some(list) = fonts.families.get_mut(&family) {
            list.push("cjk".to_owned());
        }
    }
    ctx.set_fonts(fonts);
    apply(ctx, theme);
}

pub fn apply(ctx: &egui::Context, theme: InkTheme) {
    let p = theme.palette();
    ctx.set_theme(if p.is_light {
        egui::ThemePreference::Light
    } else {
        egui::ThemePreference::Dark
    });
    ctx.all_styles_mut(|style| {
        style.visuals = if p.is_light {
            egui::Visuals::light()
        } else {
            egui::Visuals::dark()
        };
        style.visuals.panel_fill = p.panel_fill;
        style.visuals.window_fill = p.window_fill;
        style.visuals.extreme_bg_color = p.extreme_bg;
        style.visuals.faint_bg_color = p.faint_bg;
        style.visuals.widgets.inactive.bg_fill = p.widget_inactive;
        style.visuals.widgets.inactive.weak_bg_fill = p.widget_weak;
        style.visuals.widgets.hovered.bg_fill = p.widget_hovered;
        style.visuals.widgets.active.bg_fill = p.widget_active;
        style.visuals.selection.bg_fill = p.accent;
        style.visuals.hyperlink_color = p.accent;
        style.visuals.override_text_color = Some(p.ink_primary);
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(8.0, 4.0);
        style.text_styles.insert(
            TextStyle::Body,
            FontId::new(14.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(14.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(12.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(18.0, FontFamily::Proportional),
        );
    });
}
