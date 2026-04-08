/// Language selection and loading utilities.

use super::{en, es, Translations};

/// Supported UI languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    Es,
    En,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::Es => "es",
            Lang::En => "en",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code {
            "en" => Lang::En,
            _ => Lang::Es,
        }
    }
}

/// Returns the translations for the given language.
pub fn t(lang: Lang) -> &'static Translations {
    match lang {
        Lang::Es => &es::ES,
        Lang::En => &en::EN,
    }
}
