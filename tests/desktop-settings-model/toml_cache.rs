//! Cached TOML baseline rendering parity and invalidation behavior.

use desktop_settings_model::TomlRenderCache;
use desktop_settings_model::ashell::{AshellConfig, apply as ashell_apply};
use desktop_settings_model::greetd::{GreetdConfig, apply as greetd_apply};
use desktop_settings_model::regreet::{RegreetConfig, apply as regreet_apply};
use desktop_settings_model::veila::{VeilaConfig, apply as veila_apply};

#[test]
fn ashell_cached_apply_matches_uncached_across_edit_sequence() {
    let source = "# keep comment\nunknown_key = { nested = [1, 2, 3] }\nposition = \"Top\"\n";
    let config = AshellConfig::parse(source).expect("parse ashell");
    let mut cache = TomlRenderCache::from_values(config.values()).expect("seed cache");
    assert!(cache.is_initialized());

    for position in ["Bottom", "Left", "Overlay"] {
        let mut values = config.values().clone();
        values.position = Some(position.to_owned());
        let cached =
            ashell_apply::apply_cached(&config, &mut cache, &values).expect("cached ashell apply");
        let uncached = ashell_apply::apply(&config, &values).expect("uncached ashell apply");
        assert_eq!(cached, uncached);
        assert!(cached.contains("# keep comment"), "{cached}");
        assert!(
            cached.contains("unknown_key = { nested = [1, 2, 3] }"),
            "{cached}"
        );
        assert!(cached.contains(position), "{cached}");
    }

    let unchanged =
        ashell_apply::apply_cached(&config, &mut cache, config.values()).expect("unchanged");
    assert_eq!(unchanged, source);

    let mut lazy = TomlRenderCache::new();
    assert!(!lazy.is_initialized());
    let mut values = config.values().clone();
    values.language = Some("it-IT".to_owned());
    let cached = ashell_apply::apply_cached(&config, &mut lazy, &values).expect("lazy cache");
    assert_eq!(cached, ashell_apply::apply(&config, &values).unwrap());
    assert!(lazy.is_initialized());
}

#[test]
fn veila_cached_apply_preserves_layout_and_rejects_invalid_values() {
    let source = "# veila comment\ntheme = \"normandy\"\nunknown_top = 1\n\n[lock]\nacquire_timeout_seconds = 5\nunknown_lock = \"keep\"\n";
    let config = VeilaConfig::parse(source).expect("parse veila");
    let mut cache = TomlRenderCache::from_values(config.values()).expect("seed cache");

    let mut values = config.values().clone();
    values.theme = Some("catppuccin".to_owned());
    let first = veila_apply::apply_cached(&config, &mut cache, &values).expect("first veila edit");
    assert_eq!(first, veila_apply::apply(&config, &values).unwrap());
    assert!(first.contains("# veila comment"), "{first}");
    assert!(first.contains("unknown_lock = \"keep\""), "{first}");

    values.lock.as_mut().expect("lock").acquire_timeout_seconds = Some(9);
    let second =
        veila_apply::apply_cached(&config, &mut cache, &values).expect("second veila edit");
    assert_eq!(second, veila_apply::apply(&config, &values).unwrap());
    assert!(second.contains("acquire_timeout_seconds = 9"), "{second}");
    assert!(second.contains("unknown_top = 1"), "{second}");

    let mut invalid = config.values().clone();
    invalid.theme = Some("bad\nvalue".to_owned());
    assert!(veila_apply::apply_cached(&config, &mut cache, &invalid).is_err());
    assert!(veila_apply::apply(&config, &invalid).is_err());
    let recovered =
        veila_apply::apply_cached(&config, &mut cache, &values).expect("recovered veila edit");
    assert_eq!(recovered, second);

    let unchanged =
        veila_apply::apply_cached(&config, &mut cache, config.values()).expect("unchanged veila");
    assert_eq!(unchanged, source);
}

#[test]
fn greetd_cached_apply_matches_uncached_and_keeps_comments() {
    let source = "# greetd comment\n[terminal]\nvt = 1\n\n[default_session]\ncommand = \"agreety --cmd /bin/sh\"\nuser = \"greeter\"\nunknown_key = \"keep\"\n";
    let config = GreetdConfig::parse(source).expect("parse greetd");
    let mut cache = TomlRenderCache::from_values(config.values()).expect("seed greetd cache");

    let mut values = config.values().clone();
    values.default_session.as_mut().expect("session").user = Some("nobody".to_owned());
    let cached =
        greetd_apply::apply_cached(&config, &mut cache, &values).expect("cached greetd apply");
    assert_eq!(cached, greetd_apply::apply(&config, &values).unwrap());
    assert!(cached.contains("# greetd comment"), "{cached}");
    assert!(cached.contains("unknown_key = \"keep\""), "{cached}");

    values.default_session.as_mut().expect("session").command =
        Some("agreety --cmd /bin/zsh".to_owned());
    let next = greetd_apply::apply_cached(&config, &mut cache, &values).expect("next greetd");
    assert_eq!(next, greetd_apply::apply(&config, &values).unwrap());
    assert!(next.contains("agreety --cmd /bin/zsh"), "{next}");

    let mut invalid = config.values().clone();
    invalid.terminal.as_mut().expect("terminal").vt = Some(toml::Value::String("bogus".to_owned()));
    assert!(greetd_apply::apply_cached(&config, &mut cache, &invalid).is_err());
    assert_eq!(
        greetd_apply::apply_cached(&config, &mut cache, &values).unwrap(),
        next
    );
    assert_eq!(
        greetd_apply::apply_cached(&config, &mut cache, config.values()).unwrap(),
        source
    );
}

#[test]
fn regreet_cached_apply_matches_uncached_and_invalidates_on_new_baseline() {
    let source = "# regreet comment\nskip_selection = false\nunknown_top = true\n\n[background]\npath = \"/old.jpg\"\n\n[appearance]\ngreeting_msg = \"Welcome\"\n";
    let config = RegreetConfig::parse(source).expect("parse regreet");
    let mut cache = TomlRenderCache::from_values(config.values()).expect("seed regreet cache");

    let mut values = config.values().clone();
    values.background.as_mut().expect("background").path = Some("/new.jpg".to_owned());
    let cached = regreet_apply::apply_cached(&config, &mut cache, &values).expect("cached regreet");
    assert_eq!(cached, regreet_apply::apply(&config, &values).unwrap());
    assert!(cached.contains("# regreet comment"), "{cached}");
    assert!(cached.contains("unknown_top = true"), "{cached}");

    values.appearance.as_mut().expect("appearance").greeting_msg = Some("Hi there".to_owned());
    let next = regreet_apply::apply_cached(&config, &mut cache, &values).expect("next regreet");
    assert_eq!(next, regreet_apply::apply(&config, &values).unwrap());
    assert!(next.contains("Hi there"), "{next}");

    let mut invalid = config.values().clone();
    invalid.background.as_mut().expect("background").fit = Some("Stretch".to_owned());
    assert!(regreet_apply::apply_cached(&config, &mut cache, &invalid).is_err());

    let new_source = format!("{source}\n[future]\nflag = true\n");
    let new_config = RegreetConfig::parse(new_source.clone()).expect("parse new regreet");
    let mut new_cache =
        TomlRenderCache::from_values(new_config.values()).expect("seed new regreet cache");
    let mut new_values = new_config.values().clone();
    new_values.skip_selection = Some(true);
    let rendered = regreet_apply::apply_cached(&new_config, &mut new_cache, &new_values)
        .expect("new baseline render");
    assert_eq!(
        rendered,
        regreet_apply::apply(&new_config, &new_values).unwrap()
    );
    assert!(rendered.contains("[future]"), "{rendered}");
    assert!(rendered.contains("flag = true"), "{rendered}");
}

#[test]
fn unchanged_invalid_values_are_rejected_by_cached_and_uncached_apply() {
    let greetd = GreetdConfig::parse_unvalidated("").expect("empty greetd parses unvalidated");
    let mut greetd_cache =
        TomlRenderCache::from_values(greetd.values()).expect("seed greetd cache");
    assert!(greetd_apply::apply(&greetd, greetd.values()).is_err());
    assert!(greetd_apply::apply_cached(&greetd, &mut greetd_cache, greetd.values()).is_err());

    let regreet = RegreetConfig::parse_unvalidated("[background]\nfit = \"Stretch\"\n")
        .expect("invalid regreet parses unvalidated");
    let mut regreet_cache =
        TomlRenderCache::from_values(regreet.values()).expect("seed regreet cache");
    assert!(regreet_apply::apply(&regreet, regreet.values()).is_err());
    assert!(regreet_apply::apply_cached(&regreet, &mut regreet_cache, regreet.values()).is_err());

    let veila = VeilaConfig::parse("theme = \"bad\\nvalue\"\n").expect("invalid veila parses");
    let mut veila_cache = TomlRenderCache::from_values(veila.values()).expect("seed veila cache");
    assert!(veila_apply::apply(&veila, veila.values()).is_err());
    assert!(veila_apply::apply_cached(&veila, &mut veila_cache, veila.values()).is_err());
}

#[test]
fn stale_cache_reused_with_another_config_is_rejected() {
    let first = RegreetConfig::parse("skip_selection = false\n").expect("first regreet");
    let mut cache = TomlRenderCache::from_values(first.values()).expect("seed regreet cache");
    let mut values = first.values().clone();
    values.skip_selection = Some(true);
    assert!(regreet_apply::apply_cached(&first, &mut cache, &values).is_ok());

    let second = RegreetConfig::parse("skip_selection = true\n").expect("second regreet");
    let mut second_values = second.values().clone();
    second_values
        .appearance
        .get_or_insert_with(Default::default);
    let error = regreet_apply::apply_cached(&second, &mut cache, &second_values)
        .expect_err("reusing a cache across baselines must fail");
    assert!(error.to_string().contains("cache"), "{error}");

    let same_values_other_source =
        RegreetConfig::parse("skip_selection = false\n# different comment\n")
            .expect("same values other source");
    let error = regreet_apply::apply_cached(&same_values_other_source, &mut cache, &values)
        .expect_err("reusing a cache across sources must fail");
    assert!(error.to_string().contains("cache"), "{error}");

    let wrong_seed = RegreetConfig::parse("skip_selection = false\n").expect("wrong seed config");
    let other = RegreetConfig::parse("skip_selection = true\n").expect("other config");
    let mut wrong_cache =
        TomlRenderCache::from_values(other.values()).expect("seed mismatched values");
    let error = regreet_apply::apply_cached(&wrong_seed, &mut wrong_cache, wrong_seed.values())
        .expect_err("mismatched seed values must fail");
    assert!(error.to_string().contains("cache"), "{error}");
}
