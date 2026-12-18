use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use super::InkTheme;

const LOCALES_JSON: &str = include_str!("../../assets/i18n/locales.json");

/// User-selectable interface language. `Auto` detects the OS locale on startup.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Language {
    #[default]
    Auto,
    #[serde(alias = "zh-cn")]
    Zh,
    ZhTw,
    En,
    Ja,
    Es,
    Fr,
    De,
    Pt,
    Ru,
    It,
    Tr,
    Pl,
    Nl,
    Id,
}

impl Language {
    pub const ALL: [Self; 15] = [
        Self::Auto,
        Self::Zh,
        Self::ZhTw,
        Self::En,
        Self::Ja,
        Self::Es,
        Self::Fr,
        Self::De,
        Self::Pt,
        Self::Ru,
        Self::It,
        Self::Tr,
        Self::Pl,
        Self::Nl,
        Self::Id,
    ];

    pub fn resolve(self) -> Lang {
        match self {
            Self::Auto => system_lang(),
            Self::Zh => Lang::Zh,
            Self::ZhTw => Lang::ZhTw,
            Self::En => Lang::En,
            Self::Ja => Lang::Ja,
            Self::Es => Lang::Es,
            Self::Fr => Lang::Fr,
            Self::De => Lang::De,
            Self::Pt => Lang::Pt,
            Self::Ru => Lang::Ru,
            Self::It => Lang::It,
            Self::Tr => Lang::Tr,
            Self::Pl => Lang::Pl,
            Self::Nl => Lang::Nl,
            Self::Id => Lang::Id,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Zh,
    ZhTw,
    En,
    Ja,
    Es,
    Fr,
    De,
    Pt,
    Ru,
    It,
    Tr,
    Pl,
    Nl,
    Id,
}

impl Lang {
    #[cfg(test)]
    pub const ALL: [Self; 14] = [
        Self::Zh,
        Self::ZhTw,
        Self::En,
        Self::Ja,
        Self::Es,
        Self::Fr,
        Self::De,
        Self::Pt,
        Self::Ru,
        Self::It,
        Self::Tr,
        Self::Pl,
        Self::Nl,
        Self::Id,
    ];

    pub fn strings(self) -> &'static Strings {
        let bundle = locales();
        match self {
            Self::Zh => &bundle.zh,
            Self::ZhTw => &bundle.zh_tw,
            Self::En => &bundle.en,
            Self::Ja => &bundle.ja,
            Self::Es => &bundle.es,
            Self::Fr => &bundle.fr,
            Self::De => &bundle.de,
            Self::Pt => &bundle.pt,
            Self::Ru => &bundle.ru,
            Self::It => &bundle.it,
            Self::Tr => &bundle.tr,
            Self::Pl => &bundle.pl,
            Self::Nl => &bundle.nl,
            Self::Id => &bundle.id,
        }
    }

    pub fn theme_label(self, theme: InkTheme) -> &'static str {
        let s = self.strings();
        match theme {
            InkTheme::Songyan => &s.theme_songyan,
            InkTheme::Qinglv => &s.theme_qinglv,
            InkTheme::Xuanzhi => &s.theme_xuanzhi,
            InkTheme::Yanzhi => &s.theme_yanzhi,
            InkTheme::Yuebai => &s.theme_yuebai,
        }
    }

    pub fn language_label(self, language: Language) -> &'static str {
        match language {
            Language::Auto => &self.strings().lang_auto,
            Language::Zh => "简体中文",
            Language::ZhTw => "繁體中文",
            Language::En => "English",
            Language::Ja => "日本語",
            Language::Es => "Español",
            Language::Fr => "Français",
            Language::De => "Deutsch",
            Language::Pt => "Português",
            Language::Ru => "Русский",
            Language::It => "Italiano",
            Language::Tr => "Türkçe",
            Language::Pl => "Polski",
            Language::Nl => "Nederlands",
            Language::Id => "Bahasa Indonesia",
        }
    }
}

fn locales() -> &'static LocaleBundle {
    static BUNDLE: OnceLock<LocaleBundle> = OnceLock::new();
    BUNDLE.get_or_init(|| serde_json::from_str(LOCALES_JSON).expect("valid bundled locales.json"))
}

pub fn system_lang() -> Lang {
    static DETECTED: OnceLock<Lang> = OnceLock::new();
    *DETECTED.get_or_init(detect_system_lang)
}

fn parse_locale(value: &str) -> Option<Lang> {
    let first = value.split(':').next()?.trim();
    if first.is_empty() || first.eq_ignore_ascii_case("C") || first.eq_ignore_ascii_case("POSIX") {
        return None;
    }
    let normalized = first
        .split('.')
        .next()
        .unwrap_or(first)
        .replace('-', "_")
        .to_ascii_lowercase();
    if normalized.starts_with("zh_tw")
        || normalized.starts_with("zh_hk")
        || normalized.starts_with("zh_mo")
        || normalized.starts_with("zh_hant")
    {
        return Some(Lang::ZhTw);
    }
    let prefix = normalized.split('_').next().unwrap_or("");
    Some(match prefix {
        "zh" => Lang::Zh,
        "ja" => Lang::Ja,
        "es" => Lang::Es,
        "fr" => Lang::Fr,
        "de" => Lang::De,
        "pt" => Lang::Pt,
        "ru" => Lang::Ru,
        "it" => Lang::It,
        "tr" => Lang::Tr,
        "pl" => Lang::Pl,
        "nl" => Lang::Nl,
        "id" | "in" => Lang::Id,
        _ => Lang::En,
    })
}

fn detect_system_lang() -> Lang {
    for key in ["LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"] {
        if let Ok(value) = std::env::var(key)
            && let Some(lang) = parse_locale(&value)
        {
            return lang;
        }
    }
    #[cfg(windows)]
    {
        unsafe extern "system" {
            fn GetUserDefaultUILanguage() -> u16;
        }
        let id = unsafe { GetUserDefaultUILanguage() };
        if matches!(id, 0x0404 | 0x0C04 | 0x1404) {
            return Lang::ZhTw;
        }
        return match id & 0x03FF {
            0x04 => Lang::Zh,
            0x11 => Lang::Ja,
            0x0A => Lang::Es,
            0x0C => Lang::Fr,
            0x07 => Lang::De,
            0x16 => Lang::Pt,
            0x19 => Lang::Ru,
            0x10 => Lang::It,
            0x1F => Lang::Tr,
            0x15 => Lang::Pl,
            0x13 => Lang::Nl,
            0x21 => Lang::Id,
            _ => Lang::En,
        };
    }
    #[cfg(not(windows))]
    Lang::En
}

#[derive(Deserialize)]
struct LocaleBundle {
    zh: Strings,
    zh_tw: Strings,
    en: Strings,
    ja: Strings,
    es: Strings,
    fr: Strings,
    de: Strings,
    pt: Strings,
    ru: Strings,
    it: Strings,
    tr: Strings,
    pl: Strings,
    nl: Strings,
    id: Strings,
}

#[derive(Deserialize)]
pub struct Strings {
    pub tip_close: String,
    pub tip_maximize: String,
    pub tip_minimize: String,
    pub tip_play_pause: String,
    pub tip_stop: String,
    pub tip_prev: String,
    pub tip_next: String,
    pub tip_fullscreen: String,
    pub tip_mute: String,
    pub btn_settings: String,
    pub btn_tracks: String,
    pub track_video: String,
    pub track_audio: String,
    pub track_sub: String,
    pub load_subtitle: String,
    pub none: String,
    pub external_suffix: String,
    pub open_file: String,
    pub new_window: String,
    pub settings_ellipsis: String,
    pub play: String,
    pub pause: String,
    pub stop: String,
    pub prev_file: String,
    pub next_file: String,
    pub chapters: String,
    pub no_chapters: String,
    pub video_tracks: String,
    pub audio_tracks: String,
    pub sub_tracks: String,
    pub speed: String,
    pub aspect: String,
    pub aspect_default: String,
    pub rotation: String,
    pub av_sync: String,
    pub sub_sync: String,
    pub audio_sync: String,
    pub sec_unit: String,
    pub ink_theme: String,
    pub language: String,
    pub fullscreen: String,
    pub on_top: String,
    pub screenshot: String,
    pub close: String,
    pub quit: String,
    pub muted: String,
    pub drop_hint: String,
    pub loading: String,
    pub settings_title: String,
    pub lang_auto: String,
    pub visible_controls: String,
    pub ctrl_play_pause: String,
    pub ctrl_stop: String,
    pub ctrl_prev: String,
    pub ctrl_next: String,
    pub ctrl_time: String,
    pub ctrl_seek: String,
    pub ctrl_volume: String,
    pub ctrl_speed: String,
    pub ctrl_tracks: String,
    pub ctrl_more: String,
    pub ctrl_fullscreen: String,
    pub ctrl_center_play: String,
    pub reset_default: String,
    pub theme_songyan: String,
    pub theme_qinglv: String,
    pub theme_xuanzhi: String,
    pub theme_yanzhi: String,
    pub theme_yuebai: String,
    pub no_video_playing: String,
    pub screenshot_saved: String,
    pub screenshot_failed: String,
    pub cannot_play: String,
    pub filter_video: String,
    pub filter_subtitle: String,
    pub filter_all: String,
}

#[cfg(test)]
mod tests {
    use super::{parse_locale, Lang, Language};

    #[test]
    fn parses_system_locales() {
        assert_eq!(parse_locale("zh_CN.UTF-8"), Some(Lang::Zh));
        assert_eq!(parse_locale("zh_TW.UTF-8"), Some(Lang::ZhTw));
        assert_eq!(parse_locale("zh-Hant-HK"), Some(Lang::ZhTw));
        assert_eq!(parse_locale("ja_JP.UTF-8"), Some(Lang::Ja));
        assert_eq!(parse_locale("es_ES.UTF-8"), Some(Lang::Es));
        assert_eq!(parse_locale("fr_FR.UTF-8"), Some(Lang::Fr));
        assert_eq!(parse_locale("de_DE.UTF-8"), Some(Lang::De));
        assert_eq!(parse_locale("pt_BR.UTF-8"), Some(Lang::Pt));
        assert_eq!(parse_locale("ru_RU.UTF-8"), Some(Lang::Ru));
        assert_eq!(parse_locale("it_IT.UTF-8"), Some(Lang::It));
        assert_eq!(parse_locale("tr_TR.UTF-8"), Some(Lang::Tr));
        assert_eq!(parse_locale("pl_PL.UTF-8"), Some(Lang::Pl));
        assert_eq!(parse_locale("nl_NL.UTF-8"), Some(Lang::Nl));
        assert_eq!(parse_locale("id_ID.UTF-8"), Some(Lang::Id));
        assert_eq!(parse_locale("en_US.UTF-8"), Some(Lang::En));
        assert_eq!(parse_locale("C"), None);
        assert_eq!(parse_locale(""), None);
    }

    #[test]
    fn all_bundled_languages_load_and_have_non_empty_labels() {
        for lang in Lang::ALL {
            let s = lang.strings();
            assert!(!s.settings_title.is_empty());
            assert!(!s.drop_hint.is_empty());
            assert!(!s.open_file.is_empty());
            for opt in Language::ALL {
                assert!(!lang.language_label(opt).is_empty());
            }
        }
    }
}
