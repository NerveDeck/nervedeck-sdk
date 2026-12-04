//! `streamDeck.i18n`: translations from `<language>.json` (`{"Localization": {…}}`) in the plugin's
//! folder, falling back to the language without its region, then English, then the key.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use serde_json::Value;

const DEFAULT_LANGUAGE: &str = "en";

pub struct I18nProvider {
    language: Mutex<String>,
    translations: Mutex<HashMap<String, Option<Value>>>,
}

/// Translations in the app's language.
pub fn i18n() -> &'static I18nProvider {
    static I18N: OnceLock<I18nProvider> = OnceLock::new();
    I18N.get_or_init(|| {
        let language = super::info().map(|i| i.application.language.clone()).unwrap_or_else(|_| DEFAULT_LANGUAGE.into());
        I18nProvider::new(language)
    })
}

fn read(language: &str) -> Option<Value> {
    // A language is a file name here, never a path.
    if language.contains(['/', '\\', '.']) {
        return None;
    }
    let text = std::fs::read_to_string(format!("{language}.json")).ok()?;
    let parsed = serde_json::from_str::<Value>(&text).ok().and_then(|mut v| v.get_mut("Localization").map(Value::take));
    if parsed.is_none() {
        super::logger().error(format!("Failed to load translations from {language}.json: expected a JSON object under \"Localization\""));
    }
    parsed
}

impl I18nProvider {
    fn new(language: String) -> Self {
        Self { language: Mutex::new(language), translations: Default::default() }
    }

    pub fn language(&self) -> String {
        self.language.lock().unwrap().clone()
    }

    pub fn set_language(&self, language: &str) {
        *self.language.lock().unwrap() = language.to_string();
    }

    /// The translation of `key` (dots reach into objects) in the current language.
    pub fn t(&self, key: &str) -> String {
        self.translate(key, &self.language())
    }

    pub fn translate(&self, key: &str, language: &str) -> String {
        let short = language.replace('_', "-");
        let short = short.split('-').next().unwrap_or(language);
        let mut all = self.translations.lock().unwrap();
        for language in [language, short, DEFAULT_LANGUAGE] {
            let resource = all.entry(language.to_string()).or_insert_with(|| read(language));
            let found = resource.as_ref().and_then(|r| key.split('.').try_fold(r, |v, part| v.get(part)));
            match found {
                Some(Value::String(s)) if !s.is_empty() => return s.clone(),
                Some(v @ (Value::Number(_) | Value::Bool(_))) => return v.to_string(),
                _ => {}
            }
        }
        key.to_string()
    }
}
