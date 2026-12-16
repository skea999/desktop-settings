#![forbid(unsafe_code)]
//! Fluent catalogs and locale resolution for desktop-settings.

use std::env;
use std::sync::{Arc, OnceLock};

use fluent_bundle::concurrent::FluentBundle as ConcurrentFluentBundle;
use fluent_bundle::{FluentArgs, FluentResource};
use unic_langid::LanguageIdentifier;

/// English catalog.
pub const EN_US: &str = include_str!("locales/en-US/desktop-settings.ftl");

/// Italian catalog.
pub const IT_IT: &str = include_str!("locales/it-IT/desktop-settings.ftl");

/// Languages shipped with the application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Locale {
    EnUs,
    ItIt,
}

impl Locale {
    /// BCP-47 tag for this locale.
    #[must_use]
    pub const fn tag(self) -> &'static str {
        match self {
            Self::EnUs => "en-US",
            Self::ItIt => "it-IT",
        }
    }

    /// Fluent catalog for this locale.
    #[must_use]
    pub const fn catalog(self) -> &'static str {
        match self {
            Self::EnUs => EN_US,
            Self::ItIt => IT_IT,
        }
    }

    /// Parse a locale tag or POSIX locale such as `it_IT.UTF-8`.
    ///
    /// Unknown languages return `None`; any English variant maps to `en-US`
    /// and any Italian variant to `it-IT`.
    #[must_use]
    pub fn from_tag(tag: &str) -> Option<Self> {
        let language = tag
            .trim()
            .split(['_', '-', '.', '@'])
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        match language.as_str() {
            "en" => Some(Self::EnUs),
            "it" => Some(Self::ItIt),
            _ => None,
        }
    }

    /// Resolve a locale: explicit choice, then `LC_ALL`, `LC_MESSAGES`, `LANG`.
    #[must_use]
    pub fn resolve(
        explicit: Option<&str>,
        lc_all: Option<&str>,
        lc_messages: Option<&str>,
        lang: Option<&str>,
    ) -> Self {
        explicit
            .and_then(Self::from_tag)
            .or_else(|| lc_all.and_then(Self::from_tag))
            .or_else(|| lc_messages.and_then(Self::from_tag))
            .or_else(|| lang.and_then(Self::from_tag))
            .unwrap_or(Self::EnUs)
    }

    /// Resolve from `LC_ALL`, `LC_MESSAGES`, and `LANG`.
    #[must_use]
    pub fn from_env() -> Self {
        let lc_all = env::var("LC_ALL").ok();
        let lc_messages = env::var("LC_MESSAGES").ok();
        let lang = env::var("LANG").ok();
        Self::resolve(
            None,
            lc_all.as_deref(),
            lc_messages.as_deref(),
            lang.as_deref(),
        )
    }
}

type CachedBundle = ConcurrentFluentBundle<Arc<FluentResource>>;

struct CatalogCache {
    resource: OnceLock<Result<Arc<FluentResource>, String>>,
    bundle: OnceLock<Result<CachedBundle, String>>,
}

impl CatalogCache {
    const fn new() -> Self {
        Self {
            resource: OnceLock::new(),
            bundle: OnceLock::new(),
        }
    }
}

static EN_US_CACHE: CatalogCache = CatalogCache::new();
static IT_IT_CACHE: CatalogCache = CatalogCache::new();

fn catalog_cache(locale: Locale) -> &'static CatalogCache {
    match locale {
        Locale::EnUs => &EN_US_CACHE,
        Locale::ItIt => &IT_IT_CACHE,
    }
}

/// Loaded Fluent catalog for one locale.
///
/// The concurrent bundle uses a mutex-backed memoizer, so one parsed catalog
/// can be shared safely by every translator and thread.
pub struct Translator {
    locale: Locale,
    bundle: &'static CachedBundle,
}

impl Translator {
    /// Parse and install one catalog once per locale, then reuse the bundle.
    pub fn new(locale: Locale) -> Result<Self, I18nError> {
        let identifier: LanguageIdentifier = locale
            .tag()
            .parse()
            .map_err(|error| I18nError::Locale(format!("{error:?}")))?;
        let cache = catalog_cache(locale);
        let resource = match cache.resource.get_or_init(|| {
            FluentResource::try_new(locale.catalog().to_owned())
                .map(Arc::new)
                .map_err(|(_, errors)| format!("{errors:?}"))
        }) {
            Ok(resource) => resource,
            Err(errors) => {
                return Err(I18nError::Parse {
                    locale: locale.tag(),
                    errors: errors.clone(),
                });
            }
        };
        let bundle = match cache.bundle.get_or_init(move || {
            let mut bundle = ConcurrentFluentBundle::new_concurrent(vec![identifier]);
            bundle
                .add_resource(Arc::clone(resource))
                .map(|()| bundle)
                .map_err(|errors| format!("{errors:?}"))
        }) {
            Ok(bundle) => bundle,
            Err(errors) => {
                return Err(I18nError::Bundle {
                    locale: locale.tag(),
                    errors: errors.clone(),
                });
            }
        };
        Ok(Self { locale, bundle })
    }

    #[must_use]
    pub fn locale(&self) -> Locale {
        self.locale
    }

    /// Translate a key, returning `None` when it is absent.
    #[must_use]
    pub fn try_text(&self, key: &str) -> Option<String> {
        self.format(key, None)
    }

    /// Translate a key, falling back to the key itself.
    #[must_use]
    pub fn text(&self, key: &str) -> String {
        self.try_text(key).unwrap_or_else(|| key.to_owned())
    }

    /// Translate a key with Fluent arguments.
    #[must_use]
    pub fn format(&self, key: &str, args: Option<&FluentArgs>) -> Option<String> {
        let message = self.bundle.get_message(key)?;
        let value = message.value()?;
        let mut errors = Vec::new();
        Some(
            self.bundle
                .format_pattern(value, args, &mut errors)
                .into_owned(),
        )
    }

    /// Translate a key with string arguments.
    #[must_use]
    pub fn format_args(&self, key: &str, args: &[(&str, &str)]) -> Option<String> {
        if args.is_empty() {
            return self.format(key, None);
        }
        let mut fluent = FluentArgs::with_capacity(args.len());
        for (name, value) in args {
            fluent.set(*name, *value);
        }
        self.format(key, Some(&fluent))
    }
}

/// Failure while loading a catalog.
#[derive(Debug, thiserror::Error)]
pub enum I18nError {
    #[error("invalid locale identifier: {0}")]
    Locale(String),
    #[error("cannot parse the {locale} catalog: {errors}")]
    Parse {
        locale: &'static str,
        errors: String,
    },
    #[error("cannot install the {locale} catalog: {errors}")]
    Bundle {
        locale: &'static str,
        errors: String,
    },
}
