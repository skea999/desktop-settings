//! Veila typed model round-trips.

use desktop_settings_model::Error;
use desktop_settings_model::veila::{VeilaConfig, apply::apply};

const SAMPLE: &str = "# keep\ntheme = \"normandy\"\n\n[lock]\nacquire_timeout_seconds = 5\nauto_reload_config = true\nlog_to_file = false\nhide_cursor = true\nscreen_off_seconds = 30\navatar_path = \"/home/alice/avatar.png\"\n\n[idle]\nenabled = true\nlock_after_seconds = 300\nlock_before_sleep = true\n\n[battery]\nenabled = true\nrefresh_seconds = 30\n\n[fingerprint]\nenabled = false\nmax_failed_attempts = 3\n\n[weather]\nenabled = true\nlocation = \"Rome,IT\"\nrefresh_minutes = 30\nunit = \"celsius\"\n\n[background]\nmode = \"gradient\"\n";

#[test]
fn reads_the_managed_subset() {
    let config = VeilaConfig::parse(SAMPLE).expect("parse Veila");
    let values = config.values();

    assert_eq!(values.theme.as_deref(), Some("normandy"));
    let lock = values.lock.as_ref().unwrap();
    assert_eq!(lock.acquire_timeout_seconds, Some(5));
    assert_eq!(lock.hide_cursor, Some(true));
    assert_eq!(lock.screen_off_seconds, Some(30));
    let idle = values.idle.as_ref().unwrap();
    assert_eq!(idle.lock_after_seconds, Some(300));
    assert_eq!(values.battery.as_ref().unwrap().refresh_seconds, Some(30));
    assert_eq!(
        values.fingerprint.as_ref().unwrap().max_failed_attempts,
        Some(3)
    );
    let weather = values.weather.as_ref().unwrap();
    assert_eq!(weather.location.as_deref(), Some("Rome,IT"));
    assert_eq!(weather.unit.as_deref(), Some("celsius"));
}

#[test]
fn apply_preserves_comments_and_unmanaged_groups() {
    let config = VeilaConfig::parse(SAMPLE).expect("parse Veila");
    let mut values = config.values().clone();
    values.theme = Some("catppuccin".to_owned());
    values.idle.as_mut().unwrap().lock_after_seconds = Some(600);

    let rendered = apply(&config, &values).expect("apply Veila");

    assert!(rendered.contains("# keep"));
    assert!(rendered.contains("[background]"));
    assert!(rendered.contains("mode = \"gradient\""));
    let reparsed = VeilaConfig::parse(rendered).expect("reparse Veila");
    let reparsed = reparsed.values();
    assert_eq!(reparsed.theme.as_deref(), Some("catppuccin"));
    assert_eq!(
        reparsed.idle.as_ref().unwrap().lock_after_seconds,
        Some(600)
    );
}

#[test]
fn clearing_an_optional_value_removes_the_key() {
    let config = VeilaConfig::parse(SAMPLE).expect("parse Veila");
    let mut values = config.values().clone();
    values.lock.as_mut().unwrap().suspend_seconds = None;

    let rendered = apply(&config, &values).expect("apply Veila");

    assert!(!rendered.contains("suspend_seconds"));
}

#[test]
fn reads_and_writes_layered_background() {
    let source = "# layered\n[background]\nmode = \"layered\"\n\n[background.layered.base]\nmode = \"gradient\"\ncolor = \"#101010\"\n[background.layered.base.gradient]\ntop_left = \"#111111\"\nbottom_right = \"#222222\"\n[background.layered.base.radial]\ncenter = \"#333333\"\nradius = 70\n\n[[background.layered.blobs]]\ncolor = \"#abcdef\"\nopacity = 40\nx = 20\ny = 30\nsize = 55\n";
    let config = VeilaConfig::parse(source).expect("parse veila");
    let layered = config
        .values()
        .background
        .as_ref()
        .and_then(|background| background.layered.as_ref())
        .expect("layered");
    let base = layered.base.as_ref().expect("base");
    assert_eq!(base.mode.as_deref(), Some("gradient"));
    assert_eq!(base.color.as_deref(), Some("#101010"));
    assert_eq!(
        base.gradient.as_ref().unwrap().top_left.as_deref(),
        Some("#111111")
    );
    assert_eq!(
        base.radial.as_ref().unwrap().center.as_deref(),
        Some("#333333")
    );
    assert_eq!(layered.blobs.len(), 1);
    let blob = &layered.blobs[0];
    assert_eq!(blob.color.as_deref(), Some("#abcdef"));
    assert_eq!(blob.opacity, Some(40));
    assert_eq!(blob.x, Some(20));
    assert_eq!(blob.y, Some(30));
    assert_eq!(blob.size, Some(55));

    let mut desired = config.values().clone();
    let background = desired.background.as_mut().unwrap();
    let layered = background.layered.as_mut().unwrap();
    layered.base.as_mut().unwrap().mode = Some("radial".to_owned());
    layered.blobs[0].opacity = Some(88);
    layered.blobs.push(Default::default());

    let rendered = apply(&config, &desired).expect("apply veila");
    assert!(rendered.contains("# layered"));
    assert!(rendered.contains("[[background.layered.blobs]]"));
    let reparsed = VeilaConfig::parse(rendered).expect("reparse");
    let layered = reparsed
        .values()
        .background
        .as_ref()
        .unwrap()
        .layered
        .as_ref()
        .unwrap();
    assert_eq!(
        layered.base.as_ref().unwrap().mode.as_deref(),
        Some("radial")
    );
    assert_eq!(layered.blobs[0].opacity, Some(88));
    assert_eq!(layered.blobs.len(), 2);
}

#[test]
fn reads_all_visual_groups_and_preserves_unknown_keys() {
    let source = "# visuals comment\n[visuals.input]\nplaceholder = \"Password\"\nreveal_on_interaction = true\nreveal_mode = \"full\"\nfont_style = \"italic\"\nfont_size = 18\nmask_color = \"#ffffff\"\nhalign = \"center\"\nvalign = \"bottom\"\nx = -12\ny = 34\nrelative_to = \"always\"\nunknown_key = \"keep\"\n\n[visuals.avatar]\nenabled = true\nimage_path = \"/tmp/a.png\"\nring_width = 2\n\n[visuals.username]\nenabled = false\ntext = \"alice\"\nfont_weight = 500\n\n[visuals.clock]\nenabled = true\nstyle = \"stacked\"\nformat = \"12h\"\nmeridiem_font_size = 20\nmeridiem_x = 4\nmeridiem_y = 6\n[visuals.date]\nenabled = true\nformat = \"iso\"\n[visuals.placeholder]\nenabled = true\ncolor = \"#eeeeee\"\n[visuals.reveal]\nmode = \"hidden\"\ntext = \"hidden\"\n[visuals.status]\nenabled = true\nmode = \"external\"\npending_color = \"#aaaaaa\"\n[visuals.eye]\nenabled = true\n[visuals.caps_lock]\nenabled = false\n[visuals.keyboard]\nenabled = true\nbackground_size = 44\n[visuals.battery]\nenabled = true\nsize = 18\n[visuals.power_status]\nenabled = true\n[visuals.power.suspend]\nenabled = true\nconfirm = false\n[visuals.power.reboot]\nenabled = true\nconfirm = true\n[visuals.power.poweroff]\nenabled = false\n[visuals.grid]\nenabled = true\ncell_size = 32\nmajor_every = 2\n[visuals.weather.icon]\nenabled = true\nsize = 36\nopacity = 70\n[visuals.weather.temperature]\nenabled = true\nletter_spacing = 1\nfont_style = \"normal\"\n[visuals.weather.location]\nenabled = false\ncolor = \"#bbbbbb\"\n[visuals.now_playing]\nenabled = true\nfade_duration_ms = 250\n[visuals.now_playing.artwork]\nenabled = true\nopacity = 80\n[visuals.now_playing.artist]\nenabled = true\nwidth = 200\n[visuals.now_playing.title]\nenabled = false\nfont_size = 15\n[visuals.outputs]\nui_mode = \"single\"\nui_output = \"eDP-1\"\n[visuals.palette]\nforeground = \"#111111\"\nmuted = \"#222222\"\npending = \"#333333\"\nrejected = \"#444444\"\n\n[[visuals.backdrop]]\nname = \"card\"\nenabled = true\nshow_when = \"weather\"\nmode = \"blur\"\nblur_strength = 10\nradius = 8\nborder_width = 1\nfull_width = false\nfull_height = true\ninset_top = 2\ninset_bottom = 3\ninset_left = 4\ninset_right = 5\nwidth = 300\nheight = 60\nrotate = 90\nz = 4\nhalign = \"right\"\nvalign = \"top\"\nx = -20\ny = 10\nrelative_to = \"input\"\ncustom_backdrop = 7\n\n[[visuals.layer]]\nname = \"header\"\nenabled = true\nkind = \"icon\"\ntext = \"logo\"\nfont_family = \"Mono\"\nfont_weight = 600\nfont_style = \"italic\"\nfont_size = 20\nbackground_color = \"#000000\"\nwidth = 100\nheight = 30\npadding = 4\nradius = 6\nz = 9\nhalign = \"left\"\nvalign = \"center\"\nx = 12\ny = 14\nrelative_to = \"backdrop\"\n";
    let config = VeilaConfig::parse(source).expect("parse veila");
    let visuals = config.values().visuals.as_ref().expect("visuals");
    let input = visuals.input.as_ref().expect("input");
    assert_eq!(input.placeholder.as_deref(), Some("Password"));
    assert_eq!(input.reveal_on_interaction, Some(true));
    assert_eq!(input.reveal_mode.as_deref(), Some("full"));
    assert_eq!(input.font_style.as_deref(), Some("italic"));
    assert_eq!(input.font_size, Some(18));
    assert_eq!(input.position.halign.as_deref(), Some("center"));
    assert_eq!(input.position.valign.as_deref(), Some("bottom"));
    assert_eq!(input.position.x, Some(-12));
    assert_eq!(input.position.y, Some(34));
    assert_eq!(input.position.relative_to.as_deref(), Some("always"));
    assert_eq!(visuals.avatar.as_ref().unwrap().ring_width, Some(2));
    assert_eq!(
        visuals.username.as_ref().unwrap().text.as_deref(),
        Some("alice")
    );
    let clock = visuals.clock.as_ref().unwrap();
    assert_eq!(clock.style.as_deref(), Some("stacked"));
    assert_eq!(clock.format.as_deref(), Some("12h"));
    assert_eq!(clock.meridiem_x, Some(4));
    assert_eq!(
        visuals.date.as_ref().unwrap().format.as_deref(),
        Some("iso")
    );
    assert_eq!(
        visuals.placeholder.as_ref().unwrap().color.as_deref(),
        Some("#eeeeee")
    );
    assert_eq!(
        visuals.reveal.as_ref().unwrap().mode.as_deref(),
        Some("hidden")
    );
    assert_eq!(
        visuals.status.as_ref().unwrap().mode.as_deref(),
        Some("external")
    );
    assert_eq!(visuals.eye.as_ref().unwrap().enabled, Some(true));
    assert_eq!(visuals.caps_lock.as_ref().unwrap().enabled, Some(false));
    assert_eq!(visuals.keyboard.as_ref().unwrap().background_size, Some(44));
    assert_eq!(visuals.battery.as_ref().unwrap().size, Some(18));
    assert_eq!(visuals.power_status.as_ref().unwrap().enabled, Some(true));
    let power = visuals.power.as_ref().unwrap();
    assert_eq!(power.suspend.as_ref().unwrap().enabled, Some(true));
    assert_eq!(power.reboot.as_ref().unwrap().confirm, Some(true));
    assert_eq!(power.poweroff.as_ref().unwrap().enabled, Some(false));
    let grid = visuals.grid.as_ref().unwrap();
    assert_eq!(grid.cell_size, Some(32));
    assert_eq!(grid.major_every, Some(2));
    let weather = visuals.weather.as_ref().unwrap();
    assert_eq!(weather.icon.as_ref().unwrap().opacity, Some(70));
    assert_eq!(
        weather.temperature.as_ref().unwrap().letter_spacing,
        Some(1)
    );
    assert_eq!(weather.location.as_ref().unwrap().enabled, Some(false));
    let now_playing = visuals.now_playing.as_ref().unwrap();
    assert_eq!(now_playing.fade_duration_ms, Some(250));
    assert_eq!(now_playing.artwork.as_ref().unwrap().opacity, Some(80));
    assert_eq!(now_playing.artist.as_ref().unwrap().width, Some(200));
    assert_eq!(now_playing.title.as_ref().unwrap().font_size, Some(15));
    let outputs = visuals.outputs.as_ref().unwrap();
    assert_eq!(outputs.ui_mode.as_deref(), Some("single"));
    assert_eq!(outputs.ui_output.as_deref(), Some("eDP-1"));
    let palette = visuals.palette.as_ref().unwrap();
    assert_eq!(palette.foreground.as_deref(), Some("#111111"));
    assert_eq!(palette.rejected.as_deref(), Some("#444444"));
    assert_eq!(visuals.backdrop.len(), 1);
    let backdrop = &visuals.backdrop[0];
    assert_eq!(backdrop.name.as_deref(), Some("card"));
    assert_eq!(backdrop.show_when.as_deref(), Some("weather"));
    assert_eq!(backdrop.blur_strength, Some(10));
    assert_eq!(backdrop.inset_right, Some(5));
    assert_eq!(backdrop.rotate, Some(90));
    assert_eq!(backdrop.z, Some(4));
    assert_eq!(backdrop.position.x, Some(-20));
    assert_eq!(backdrop.position.relative_to.as_deref(), Some("input"));
    assert_eq!(visuals.layer.len(), 1);
    let layer = &visuals.layer[0];
    assert_eq!(layer.kind.as_deref(), Some("icon"));
    assert_eq!(layer.font_weight, Some(600));
    assert_eq!(layer.padding, Some(4));
    assert_eq!(layer.z, Some(9));
    assert_eq!(layer.position.y, Some(14));

    let mut desired = config.values().clone();
    let visuals_mut = desired.visuals.as_mut().unwrap();
    visuals_mut.clock.as_mut().unwrap().font_size = Some(96);
    visuals_mut.backdrop[0].z = Some(11);
    visuals_mut.layer.push(Default::default());
    visuals_mut.outputs.as_mut().unwrap().ui_mode = Some("all".to_owned());
    let rendered = apply(&config, &desired).expect("apply veila");
    assert!(rendered.contains("# visuals comment"));
    assert!(rendered.contains("unknown_key = \"keep\""));
    assert!(rendered.contains("custom_backdrop = 7"));
    let reparsed = VeilaConfig::parse(rendered).expect("reparse");
    let visuals = reparsed.values().visuals.as_ref().unwrap();
    assert_eq!(visuals.clock.as_ref().unwrap().font_size, Some(96));
    assert_eq!(visuals.backdrop[0].z, Some(11));
    assert_eq!(visuals.layer.len(), 2);
    assert_eq!(
        visuals.outputs.as_ref().unwrap().ui_mode.as_deref(),
        Some("all")
    );
}

#[test]
fn apply_does_not_add_empty_arrays_or_tables() {
    let source =
        "[background]\nmode = \"solid\"\ncolor = \"#000000\"\n\n[visuals.clock]\nenabled = true\n";
    let config = VeilaConfig::parse(source).expect("parse veila");
    let mut values = config.values().clone();
    values.background.as_mut().unwrap().mode = Some("radial".to_owned());
    let rendered = apply(&config, &values).expect("apply veila");
    assert!(!rendered.contains("outputs"));
    assert!(!rendered.contains("slideshow"));
    assert!(!rendered.contains("backdrop"));
    assert!(!rendered.contains("layer ="));
}

#[test]
fn invalid_toml_is_an_error() {
    let error = VeilaConfig::parse("[lock\n").expect_err("invalid TOML");

    assert!(matches!(error, Error::Invalid(_)));
}

#[test]
fn reads_and_writes_background_and_now_playing() {
    let source = "[background]\nmode = \"gradient\"\nscaling = \"fill\"\nblur_strength = 5\n[background.gradient]\ntop_left = \"#112233\"\nbottom_right = \"#445566\"\n[[background.outputs]]\nname = \"eDP-1\"\npath = \"/wall.png\"\n[now_playing]\ninclude_players = [\"spotify\"]\n";
    let config = VeilaConfig::parse(source).expect("parse veila");
    let values = config.values();
    assert_eq!(
        values.background.as_ref().unwrap().mode.as_deref(),
        Some("gradient")
    );
    assert_eq!(values.background.as_ref().unwrap().outputs.len(), 1);
    assert_eq!(
        values.now_playing.as_ref().unwrap().include_players,
        vec!["spotify"]
    );

    let mut desired = values.clone();
    desired.background.as_mut().unwrap().blur_strength = Some(9);
    let rendered =
        desktop_settings_model::veila::apply::apply(&config, &desired).expect("apply veila");
    let reparsed = VeilaConfig::parse(rendered).expect("reparse");
    assert_eq!(
        reparsed.values().background.as_ref().unwrap().blur_strength,
        Some(9)
    );
}

#[test]
fn apply_reconciles_arrays_of_tables_and_preserves_source_details() {
    use desktop_settings_model::veila::{BackgroundOutput, LayeredBlob};

    let source = r##"# top
[background]
mode = "file"

[[background.outputs]]
# first output
name = "eDP-1"
path = "/a.png"
custom_output = "keep-a"

[[background.outputs]]
# second output
name = "HDMI-A-1"
path = "/b.png"
custom_output = "keep-b"

[background.layered.base]
mode = "solid"
color = "#101010"
custom_base = "keep-base"

[[background.layered.blobs]]
# first blob
color = "#111111"
opacity = 10
custom_blob = "keep-blob"
"##;
    let config = VeilaConfig::parse(source).expect("parse arrays");
    let mut desired = config.values().clone();
    let background = desired.background.as_mut().unwrap();
    background.outputs.remove(1);
    background.outputs.insert(
        0,
        BackgroundOutput {
            name: "DP-1".to_owned(),
            path: "/new.png".to_owned(),
        },
    );
    let layered = background.layered.as_mut().unwrap();
    layered.base = None;
    layered.blobs[0].opacity = Some(42);
    layered.blobs.push(LayeredBlob {
        color: Some("#222222".to_owned()),
        ..Default::default()
    });

    let rendered = apply(&config, &desired).expect("apply arrays");
    let reparsed = VeilaConfig::parse(&rendered).expect("reparse arrays");
    let output = reparsed.values().background.as_ref().unwrap();
    let names: Vec<&str> = output
        .outputs
        .iter()
        .map(|item| item.name.as_str())
        .collect();
    assert_eq!(names, ["DP-1", "eDP-1"]);
    assert_eq!(output.outputs[1].path, "/a.png");
    let layered = output.layered.as_ref().unwrap();
    assert_eq!(layered.blobs.len(), 2);
    assert_eq!(layered.blobs[0].opacity, Some(42));
    assert_eq!(layered.blobs[1].color.as_deref(), Some("#222222"));

    assert!(rendered.contains("# first output"), "{rendered}");
    assert!(
        rendered.contains("custom_output = \"keep-a\""),
        "{rendered}"
    );
    assert!(!rendered.contains("HDMI-A-1"), "{rendered}");
    assert!(
        !rendered.contains("custom_output = \"keep-b\""),
        "{rendered}"
    );
    assert!(rendered.contains("# first blob"), "{rendered}");
    assert!(
        rendered.contains("custom_blob = \"keep-blob\""),
        "{rendered}"
    );
    assert!(
        rendered.contains("custom_base = \"keep-base\""),
        "{rendered}"
    );
    assert!(rendered.contains("[background.layered.base]"), "{rendered}");
    assert!(!rendered.contains("mode = \"solid\""), "{rendered}");
    assert!(!rendered.contains("#101010"), "{rendered}");
}

#[test]
fn apply_rejects_control_characters_in_strings() {
    let config = VeilaConfig::parse("theme = \"normandy\"\n").expect("parse");
    let mut desired = config.values().clone();
    desired.theme = Some("bad\u{7}theme".to_owned());
    let error = apply(&config, &desired).expect_err("control character");
    assert!(matches!(error, Error::Invalid(_)));
}

#[test]
fn inline_table_edit_merges_managed_key_and_keeps_unknowns_and_comment() {
    let source = "# keep\nbackground = { mode = \"solid\", color = \"#101010\", custom = 1 } # inline note\n";
    let config = VeilaConfig::parse(source).expect("parse inline background");
    let mut desired = config.values().clone();
    desired.background.as_mut().expect("background").mode = Some("gradient".to_owned());

    let rendered = apply(&config, &desired).expect("apply inline background");

    assert!(rendered.contains("# keep"), "{rendered}");
    assert!(rendered.contains("mode = \"gradient\""), "{rendered}");
    assert!(rendered.contains("color = \"#101010\""), "{rendered}");
    assert!(rendered.contains("custom = 1"), "{rendered}");
    assert!(rendered.contains("# inline note"), "{rendered}");
    let reparsed = VeilaConfig::parse(&rendered).expect("reparse inline background");
    assert_eq!(
        reparsed
            .values()
            .background
            .as_ref()
            .unwrap()
            .mode
            .as_deref(),
        Some("gradient")
    );
}
