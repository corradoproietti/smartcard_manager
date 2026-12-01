use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Italian = 0,
    English = 1,
}

static CURRENT_LANG: AtomicU8 = AtomicU8::new(0);

/// Inizializza il sistema di internazionalizzazione rilevando la lingua di sistema
pub fn init_i18n() {
    let lang = detect_system_language();
    set_language(lang);
}

/// Rileva la lingua dell'ambiente utente (LANG, LC_ALL, LC_MESSAGES)
pub fn detect_system_language() -> Language {
    let vars = ["LC_ALL", "LC_MESSAGES", "LANG"];
    for var in vars {
        if let Ok(val) = std::env::var(var) {
            let lower = val.to_lowercase();
            if lower.starts_with("it") {
                return Language::Italian;
            }
            if lower.starts_with("en") {
                return Language::English;
            }
        }
    }
    // Default a Inglese se il sistema non è esplicitamente in Italiano
    Language::English
}

/// Restituisce la lingua attualmente attiva
pub fn current_language() -> Language {
    match CURRENT_LANG.load(Ordering::SeqCst) {
        0 => Language::Italian,
        _ => Language::English,
    }
}

/// Imposta la lingua attiva a runtime
pub fn set_language(lang: Language) {
    let val = match lang {
        Language::Italian => 0,
        Language::English => 1,
    };
    CURRENT_LANG.store(val, Ordering::SeqCst);
}

/// Restituisce la stringa localizzata in base alla lingua corrente
#[inline]
pub fn tr<'a>(it: &'a str, en: &'a str) -> &'a str {
    match current_language() {
        Language::Italian => it,
        Language::English => en,
    }
}
