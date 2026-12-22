use std::sync::{Arc, OnceLock};

use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId, TextStyle};
use serde::{Deserialize, Serialize};

const CJK_FONT: &[u8] = include_bytes!("../../assets/fonts/DroidSansFallbackFull.ttf");

/// Traditional Chinese ink-wash (水墨国风) color palettes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum InkTheme {
    #[default]
    Songyan,
    Qinglv,
    Xuanzhi,
    Yanzhi,
    Yuebai,
}

#[derive(Clone, Copy, Debug)]
pub struct ThemePalette {
    pub is_light: bool,
    pub bg_top: Color32, pub bg_bottom: Color32, pub moon: Color32,
    pub mountain_far: Color32, pub mountain_mid: Color32, pub mountain_near: Color32,
    pub mist: Color32, pub water_line: Color32, pub accent: Color32, pub accent_text: Color32,
    pub ink_primary: Color32, pub ink_muted: Color32, pub bar_fill: Color32,
    pub titlebar_fill: Color32, pub menu_fill: Color32, pub menu_stroke: Color32,
    pub panel_fill: Color32, pub window_fill: Color32, pub extreme_bg: Color32,
    pub faint_bg: Color32, pub widget_inactive: Color32, pub widget_weak: Color32,
    pub widget_hovered: Color32, pub widget_active: Color32, pub border_focused: Color32,
    pub border_unfocused: Color32, pub border_outer: Color32, pub notice_text: Color32,
}

const fn c(r: u8, g: u8, b: u8) -> [u8; 4] { [r, g, b, 255] }
fn to_c([r, g, b, a]: [u8; 4]) -> Color32 {
    if a == 255 { Color32::from_rgb(r, g, b) } else { Color32::from_rgba_unmultiplied(r, g, b, a) }
}

fn build_palette(is_light: bool, v: [[u8; 4]; 28]) -> ThemePalette {
    let f = |i: usize| to_c(v[i]);
    ThemePalette {
        is_light,
        bg_top: f(0), bg_bottom: f(1), moon: f(2), mountain_far: f(3), mountain_mid: f(4),
        mountain_near: f(5), mist: f(6), water_line: f(7), accent: f(8), accent_text: f(9),
        ink_primary: f(10), ink_muted: f(11), bar_fill: f(12), titlebar_fill: f(13),
        menu_fill: f(14), menu_stroke: f(15), panel_fill: f(16), window_fill: f(17),
        extreme_bg: f(18), faint_bg: f(19), widget_inactive: f(20), widget_weak: f(21),
        widget_hovered: f(22), widget_active: f(23), border_focused: f(24),
        border_unfocused: f(25), border_outer: f(26), notice_text: f(27),
    }
}

impl InkTheme {
    pub const ALL: [Self; 5] = [Self::Songyan, Self::Qinglv, Self::Xuanzhi, Self::Yanzhi, Self::Yuebai];

    pub fn palette(self) -> ThemePalette {
        static CACHE: OnceLock<[ThemePalette; 5]> = OnceLock::new();
        let all = CACHE.get_or_init(|| [
            // 松烟墨（暗·默认）
            build_palette(false, [
                c(26,29,32), c(15,17,20), [228,222,208,20], c(38,43,48), c(28,32,37), c(20,23,27),
                [195,200,205,22], [185,190,195,28], c(198,62,48), c(248,243,232), c(232,226,214),
                c(168,162,150), [18,20,23,218], [16,18,21,196], c(24,26,30), c(66,68,74),
                c(18,20,22), c(25,27,31), c(12,14,16), c(32,35,40), c(35,38,44), c(28,30,35),
                c(50,54,62), c(66,70,80), c(218,212,200), c(86,88,95), [0,0,0,220], c(246,214,166),
            ]),
            // 青绿山水（暗）
            build_palette(false, [
                c(19,32,35), c(11,19,22), [212,230,222,22], c(34,62,65), c(25,48,52), c(17,34,38),
                [150,205,198,24], [136,194,188,30], c(202,154,78), c(20,24,24), c(220,234,230),
                c(142,174,170), [14,25,28,220], [12,22,25,198], c(18,31,35), c(56,86,90),
                c(14,24,27), c(19,32,36), c(9,16,19), c(26,44,48), c(28,48,52), c(22,38,42),
                c(42,69,74), c(56,88,94), c(175,208,202), c(64,90,94), [0,0,0,220], c(242,214,156),
            ]),
            // 宣纸淡墨（亮）
            build_palette(true, [
                c(243,237,224), c(226,217,198), [255,252,244,130], c(191,183,166), c(152,145,130),
                c(108,103,93), [247,242,232,145], [92,88,80,42], c(184,56,43), c(250,245,236),
                c(34,33,30), c(88,83,74), [242,236,223,232], [238,231,216,220], c(244,238,226),
                c(178,170,154), c(240,234,220), c(245,240,228), c(224,216,198), c(232,224,208),
                c(226,218,202), c(234,227,212), c(212,203,185), c(196,186,167), c(76,72,65),
                c(168,160,145), [50,46,40,140], c(148,38,28),
            ]),
            // 胭脂夜雨（暗）
            build_palette(false, [
                c(31,23,28), c(18,13,17), [236,214,216,20], c(56,39,48), c(42,29,37), c(29,20,26),
                [212,174,184,22], [206,168,178,28], c(202,74,92), c(250,242,242), c(238,227,224),
                c(178,158,164), [25,18,23,220], [22,16,20,198], c(31,23,28), c(86,62,74),
                c(24,18,22), c(32,24,29), c(16,11,15), c(42,31,38), c(46,34,42), c(36,27,33),
                c(66,48,59), c(84,60,74), c(220,196,202), c(98,76,86), [0,0,0,220], c(246,198,206),
            ]),
            // 月白瓷青（亮）
            build_palette(true, [
                c(234,240,240), c(212,224,227), [252,255,255,145], c(172,190,198), c(131,154,166),
                c(86,111,125), [242,248,249,150], [68,92,106,44], c(178,82,62), c(248,250,250),
                c(27,42,54), c(74,96,110), [234,241,242,232], [228,236,238,220], c(236,242,243),
                c(154,174,182), c(232,239,240), c(238,244,245), c(210,222,225), c(220,230,232),
                c(214,225,228), c(224,233,235), c(196,211,216), c(178,196,203), c(56,80,96),
                c(144,164,174), [36,52,64,140], c(144,54,38),
            ]),
        ]);
        all[self as usize]
    }
}

pub fn configure(ctx: &egui::Context, theme: InkTheme) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("cjk".to_owned(), Arc::new(FontData::from_static(CJK_FONT)));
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
    ctx.set_theme(if p.is_light { egui::ThemePreference::Light } else { egui::ThemePreference::Dark });
    ctx.all_styles_mut(|style| {
        style.visuals = if p.is_light { egui::Visuals::light() } else { egui::Visuals::dark() };
        let v = &mut style.visuals;
        (v.panel_fill, v.window_fill, v.extreme_bg_color, v.faint_bg_color) =
            (p.panel_fill, p.window_fill, p.extreme_bg, p.faint_bg);
        v.widgets.inactive.bg_fill = p.widget_inactive;
        v.widgets.inactive.weak_bg_fill = p.widget_weak;
        v.widgets.hovered.bg_fill = p.widget_hovered;
        v.widgets.active.bg_fill = p.widget_active;
        (v.selection.bg_fill, v.hyperlink_color, v.override_text_color) =
            (p.accent, p.accent, Some(p.ink_primary));
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(8.0, 4.0);
        for (ts, sz) in [(TextStyle::Body, 14.0), (TextStyle::Button, 14.0), (TextStyle::Small, 12.0), (TextStyle::Heading, 18.0)] {
            style.text_styles.insert(ts, FontId::new(sz, FontFamily::Proportional));
        }
    });
}
