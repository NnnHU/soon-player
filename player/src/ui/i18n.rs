use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::player::LoopMode;
use super::InkTheme;

const LOCALES_JSON: &str = include_str!("../../assets/i18n/locales.json");

macro_rules! define_langs {
    ($($variant:ident => ($field:ident, $native:literal)),* $(,)?) => {
        /// User-selectable interface language. `Auto` detects the OS locale on startup.
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum Language {
            #[default]
            Auto,
            #[serde(alias = "zh-cn")]
            Zh,
            ZhTw, En, Ja, Es, Fr, De, Pt, Ru, It, Tr, Pl, Nl, Id,
        }

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Lang { $($variant,)* }

        #[derive(Deserialize)]
        struct LocaleBundle { $($field: Strings,)* }

        impl Language {
            pub const ALL: [Self; 15] = [Self::Auto, $(Self::$variant,)*];

            pub fn resolve(self) -> Lang {
                match self {
                    Self::Auto => system_lang(),
                    $(Self::$variant => Lang::$variant,)*
                }
            }
        }

        impl Lang {
            #[cfg(test)]
            pub const ALL: [Self; 14] = [$(Self::$variant,)*];

            pub fn strings(self) -> &'static Strings {
                let b = locales();
                match self { $(Self::$variant => &b.$field,)* }
            }

            pub fn language_label(self, language: Language) -> &'static str {
                match language {
                    Language::Auto => &self.strings().lang_auto,
                    $(Language::$variant => $native,)*
                }
            }
        }
    };
}

define_langs! {
    Zh   => (zh,    "简体中文"),
    ZhTw => (zh_tw, "繁體中文"),
    En   => (en,    "English"),
    Ja   => (ja,    "日本語"),
    Es   => (es,    "Español"),
    Fr   => (fr,    "Français"),
    De   => (de,    "Deutsch"),
    Pt   => (pt,    "Português"),
    Ru   => (ru,    "Русский"),
    It   => (it,    "Italiano"),
    Tr   => (tr,    "Türkçe"),
    Pl   => (pl,    "Polski"),
    Nl   => (nl,    "Nederlands"),
    Id   => (id,    "Bahasa Indonesia"),
}

impl Lang {
    pub fn theme_label(self, theme: InkTheme) -> &'static str {
        let s = self.strings();
        match theme {
            InkTheme::Songyan => &s.theme_songyan, InkTheme::Qinglv => &s.theme_qinglv,
            InkTheme::Xuanzhi => &s.theme_xuanzhi, InkTheme::Yanzhi => &s.theme_yanzhi,
            InkTheme::Yuebai => &s.theme_yuebai,
        }
    }

    pub fn loop_label(self, mode: LoopMode) -> &'static str {
        let s = self.strings();
        match mode {
            LoopMode::Off => &s.loop_off, LoopMode::One => &s.loop_one, LoopMode::All => &s.loop_all,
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
    let norm = first.split('.').next().unwrap_or(first).replace('-', "_").to_ascii_lowercase();
    if ["zh_tw", "zh_hk", "zh_mo", "zh_hant"].iter().any(|p| norm.starts_with(p)) {
        return Some(Lang::ZhTw);
    }
    Some(match norm.split('_').next().unwrap_or("") {
        "zh" => Lang::Zh, "ja" => Lang::Ja, "es" => Lang::Es, "fr" => Lang::Fr,
        "de" => Lang::De, "pt" => Lang::Pt, "ru" => Lang::Ru, "it" => Lang::It,
        "tr" => Lang::Tr, "pl" => Lang::Pl, "nl" => Lang::Nl, "id" | "in" => Lang::Id,
        _ => Lang::En,
    })
}

fn detect_system_lang() -> Lang {
    for key in ["LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"] {
        if let Ok(value) = std::env::var(key) && let Some(lang) = parse_locale(&value) {
            return lang;
        }
    }
    #[cfg(windows)]
    {
        unsafe extern "system" { fn GetUserDefaultUILanguage() -> u16; }
        let id = unsafe { GetUserDefaultUILanguage() };
        if matches!(id, 0x0404 | 0x0C04 | 0x1404) {
            return Lang::ZhTw;
        }
        return match id & 0x03FF {
            0x04 => Lang::Zh, 0x11 => Lang::Ja, 0x0A => Lang::Es, 0x0C => Lang::Fr,
            0x07 => Lang::De, 0x16 => Lang::Pt, 0x19 => Lang::Ru, 0x10 => Lang::It,
            0x1F => Lang::Tr, 0x15 => Lang::Pl, 0x13 => Lang::Nl, 0x21 => Lang::Id,
            _ => Lang::En,
        };
    }
    #[cfg(not(windows))]
    Lang::En
}

macro_rules! string_fields {
    ($($field:ident),* $(,)?) => {
        #[derive(Deserialize)]
        pub struct Strings { $(pub $field: String,)* }
    };
}

string_fields!(
    tip_close, tip_maximize, tip_minimize, tip_play_pause, tip_stop, tip_prev, tip_next,
    tip_fullscreen, tip_mute, btn_settings, btn_tracks, track_video, track_audio, track_sub,
    load_subtitle, none, external_suffix, open_file, new_window, settings_ellipsis, play,
    pause, stop, prev_file, next_file, chapters, no_chapters, video_tracks, audio_tracks,
    sub_tracks, speed, aspect, aspect_default, rotation, av_sync, sub_sync, audio_sync,
    sec_unit, ink_theme, language, fullscreen, on_top, screenshot, close, quit, muted,
    drop_hint, loading, settings_title, lang_auto, visible_controls, ctrl_play_pause,
    ctrl_stop, ctrl_prev, ctrl_next, ctrl_time, ctrl_seek, ctrl_volume, ctrl_speed,
    ctrl_tracks, ctrl_more, ctrl_fullscreen, ctrl_center_play, reset_default,
    theme_songyan, theme_qinglv, theme_xuanzhi, theme_yanzhi, theme_yuebai,
    no_video_playing, screenshot_saved, screenshot_failed, cannot_play, filter_media,
    filter_subtitle, filter_all, music_mode, video_mode, auto_music_mode, remember_session,
    playlist, playlist_empty, playlist_add, playlist_clear, loop_mode, loop_off, loop_one,
    loop_all, ctrl_playlist,
);

#[cfg(test)]
mod tests {
    use super::{parse_locale, Lang, Language};

    #[test]
    fn parses_system_locales() {
        for (raw, expected) in [
            ("zh_CN.UTF-8", Some(Lang::Zh)), ("zh_TW.UTF-8", Some(Lang::ZhTw)),
            ("zh-Hant-HK", Some(Lang::ZhTw)), ("ja_JP.UTF-8", Some(Lang::Ja)),
            ("es_ES.UTF-8", Some(Lang::Es)), ("fr_FR.UTF-8", Some(Lang::Fr)),
            ("de_DE.UTF-8", Some(Lang::De)), ("pt_BR.UTF-8", Some(Lang::Pt)),
            ("ru_RU.UTF-8", Some(Lang::Ru)), ("it_IT.UTF-8", Some(Lang::It)),
            ("tr_TR.UTF-8", Some(Lang::Tr)), ("pl_PL.UTF-8", Some(Lang::Pl)),
            ("nl_NL.UTF-8", Some(Lang::Nl)), ("id_ID.UTF-8", Some(Lang::Id)),
            ("en_US.UTF-8", Some(Lang::En)), ("C", None), ("", None),
        ] {
            assert_eq!(parse_locale(raw), expected);
        }
    }

    #[test]
    fn all_bundled_languages_load_and_have_non_empty_labels() {
        for lang in Lang::ALL {
            let s = lang.strings();
            assert!(!s.settings_title.is_empty() && !s.drop_hint.is_empty() && !s.open_file.is_empty());
            for opt in Language::ALL {
                assert!(!lang.language_label(opt).is_empty());
            }
        }
    }
}
