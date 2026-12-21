//! Veila typed model round-trips.

use desktop_settings_model::Error;
use desktop_settings_model::veila::{Color, VeilaConfig, VeilaValues, apply::apply};

fn color_str(color: &Option<Color>) -> Option<&str> {
    color.as_ref().and_then(Color::as_str)
}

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
fn unchanged_apply_is_byte_identical() {
    let source = "# keep\ntheme = \"normandy\"\nunknown_top = 1\n\n[lock]\nacquire_timeout_seconds = 5\nunknown_lock = \"keep\"\n";
    let config = VeilaConfig::parse(source).expect("parse Veila");

    let rendered = apply(&config, config.values()).expect("apply unchanged");

    assert_eq!(rendered, source);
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
    assert_eq!(color_str(&base.color), Some("#101010"));
    assert_eq!(
        color_str(&base.gradient.as_ref().unwrap().top_left),
        Some("#111111")
    );
    assert_eq!(
        color_str(&base.radial.as_ref().unwrap().center),
        Some("#333333")
    );
    assert_eq!(layered.blobs.len(), 1);
    let blob = &layered.blobs[0];
    assert_eq!(color_str(&blob.color), Some("#abcdef"));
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
        color_str(&visuals.placeholder.as_ref().unwrap().color),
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
    assert_eq!(color_str(&palette.foreground), Some("#111111"));
    assert_eq!(color_str(&palette.rejected), Some("#444444"));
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
        color: Some(Color::String("#222222".to_owned())),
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
    assert_eq!(color_str(&layered.blobs[1].color), Some("#222222"));

    assert!(rendered.contains("# first output"), "{rendered}");
    assert!(
        rendered.contains("custom_output = \"keep-a\""),
        "{rendered}"
    );
    assert!(!rendered.contains("HDMI-A-1"), "{rendered}");
    let dp_one = rendered.find("name = \"DP-1\"").expect("DP-1 entry");
    let dp_keep = rendered
        .find("custom_output = \"keep-b\"")
        .expect("paired unknown key");
    let edp_one = rendered.find("name = \"eDP-1\"").expect("eDP-1 entry");
    assert!(dp_one < dp_keep && dp_keep < edp_one, "{rendered}");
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

const ENUM_CASES: &[(&str, &str, &[&str])] = &[
    (
        "[background]",
        "mode",
        &["bundled", "file", "gradient", "layered", "radial", "solid"],
    ),
    (
        "[background]",
        "scaling",
        &["fill", "fit", "center", "tile", "stretch"],
    ),
    ("[background.slideshow]", "order", &["sequence", "random"]),
    ("[background.slideshow]", "mode", &["timed", "lock_only"]),
    (
        "[background.layered.base]",
        "mode",
        &["gradient", "radial", "solid"],
    ),
    ("[weather]", "unit", &["celsius", "fahrenheit"]),
    ("[visuals.input]", "reveal_mode", &["input", "full"]),
    ("[visuals.input]", "font_style", &["normal", "italic"]),
    ("[visuals.input]", "halign", &["center", "left", "right"]),
    ("[visuals.input]", "valign", &["top", "center", "bottom"]),
    ("[visuals.username]", "font_style", &["normal", "italic"]),
    ("[visuals.clock]", "font_style", &["normal", "italic"]),
    ("[visuals.clock]", "style", &["standard", "stacked"]),
    ("[visuals.clock]", "format", &["24h", "12h"]),
    (
        "[visuals.date]",
        "format",
        &[
            "long",
            "iso",
            "dmy-dots",
            "ymd-dots",
            "mdy-slash",
            "dmy-slash",
            "short",
        ],
    ),
    ("[visuals.date]", "font_style", &["normal", "italic"]),
    ("[visuals.reveal]", "mode", &["shown", "hidden"]),
    ("[visuals.reveal]", "font_style", &["normal", "italic"]),
    (
        "[visuals.status]",
        "mode",
        &["inline", "external", "hidden"],
    ),
    (
        "[visuals.weather.temperature]",
        "font_style",
        &["normal", "italic"],
    ),
    (
        "[visuals.weather.location]",
        "font_style",
        &["normal", "italic"],
    ),
    (
        "[[visuals.backdrop]]",
        "show_when",
        &["always", "battery", "now_playing", "weather"],
    ),
    ("[[visuals.backdrop]]", "mode", &["solid", "blur"]),
    (
        "[[visuals.backdrop]]",
        "halign",
        &["center", "left", "right"],
    ),
    (
        "[[visuals.backdrop]]",
        "valign",
        &["top", "center", "bottom"],
    ),
    ("[[visuals.layer]]", "kind", &["text", "icon"]),
    ("[[visuals.layer]]", "font_style", &["normal", "italic"]),
    ("[[visuals.layer]]", "halign", &["center", "left", "right"]),
    ("[[visuals.layer]]", "valign", &["top", "center", "bottom"]),
    (
        "[visuals.now_playing.artist]",
        "font_style",
        &["normal", "italic"],
    ),
    (
        "[visuals.now_playing.title]",
        "font_style",
        &["normal", "italic"],
    ),
    ("[visuals.outputs]", "ui_mode", &["all", "single"]),
];

#[test]
fn color_strings_and_arrays_roundtrip_and_preserve_representation() {
    let source = r##"# keep color comment
theme = "normandy"
[background]
mode = "layered"
color = [24, 30, 42]
tint = [10, 20, 30, 180]
unknown_background = "keep"

[background.gradient]
top_left = "#112233"
top_right = "rgb(1, 2, 3)"
bottom_left = "rgba(4, 5, 6, 0.5)"
bottom_right = "#aabbcc80"

[background.radial]
center = [1, 2, 3]
edge = "rgba(7, 8, 9, 50%)"

[background.layered.base]
mode = "solid"
color = "#abcdef"
[background.layered.base.gradient]
top_left = [8, 9, 10]
[background.layered.base.radial]
center = [11, 12, 13, 14]

[[background.layered.blobs]]
color = [ 200,100, 50 ]
opacity = 40
custom_blob = "keep"

[visuals.input]
background_color = [1, 2, 3]
border_color = "rgba(1, 2, 3, 0.25)"
mask_color = "#000000"

[visuals.palette]
foreground = [10, 20, 30]
muted = "rgb(10,20,30)"
pending = [1, 2, 3, 4]
rejected = "#01020304"
"##;
    let config = VeilaConfig::parse(source).expect("parse color source");
    let values = config.values();
    let background = values.background.as_ref().expect("background");
    assert_eq!(background.color, Some(Color::Array(vec![24, 30, 42])));
    assert_eq!(background.tint, Some(Color::Array(vec![10, 20, 30, 180])));
    let gradient = background.gradient.as_ref().expect("gradient");
    assert_eq!(gradient.top_left, Some(Color::String("#112233".to_owned())));
    assert_eq!(
        gradient.top_right,
        Some(Color::String("rgb(1, 2, 3)".to_owned()))
    );
    assert_eq!(
        gradient.bottom_left,
        Some(Color::String("rgba(4, 5, 6, 0.5)".to_owned()))
    );
    assert_eq!(
        gradient.bottom_right,
        Some(Color::String("#aabbcc80".to_owned()))
    );
    let radial = background.radial.as_ref().expect("radial");
    assert_eq!(radial.center, Some(Color::Array(vec![1, 2, 3])));
    assert_eq!(
        radial.edge,
        Some(Color::String("rgba(7, 8, 9, 50%)".to_owned()))
    );
    let layered = background.layered.as_ref().expect("layered");
    let base = layered.base.as_ref().expect("base");
    assert_eq!(base.color, Some(Color::String("#abcdef".to_owned())));
    assert_eq!(
        base.gradient.as_ref().unwrap().top_left,
        Some(Color::Array(vec![8, 9, 10]))
    );
    assert_eq!(
        base.radial.as_ref().unwrap().center,
        Some(Color::Array(vec![11, 12, 13, 14]))
    );
    assert_eq!(
        layered.blobs[0].color,
        Some(Color::Array(vec![200, 100, 50]))
    );
    let visuals = values.visuals.as_ref().expect("visuals");
    let input = visuals.input.as_ref().expect("input");
    assert_eq!(input.background_color, Some(Color::Array(vec![1, 2, 3])));
    assert_eq!(
        input.border_color,
        Some(Color::String("rgba(1, 2, 3, 0.25)".to_owned()))
    );
    assert_eq!(input.mask_color, Some(Color::String("#000000".to_owned())));
    let palette = visuals.palette.as_ref().expect("palette");
    assert_eq!(palette.foreground, Some(Color::Array(vec![10, 20, 30])));
    assert_eq!(
        palette.muted,
        Some(Color::String("rgb(10,20,30)".to_owned()))
    );
    assert_eq!(palette.pending, Some(Color::Array(vec![1, 2, 3, 4])));
    assert_eq!(
        palette.rejected,
        Some(Color::String("#01020304".to_owned()))
    );

    let mut desired = values.clone();
    desired.background.as_mut().unwrap().blur_strength = Some(5);
    let rendered = apply(&config, &desired).expect("apply unchanged colors");
    assert!(rendered.contains("# keep color comment"), "{rendered}");
    assert!(
        rendered.contains("unknown_background = \"keep\""),
        "{rendered}"
    );
    assert!(rendered.contains("custom_blob = \"keep\""), "{rendered}");
    assert!(rendered.contains("color = [24, 30, 42]"), "{rendered}");
    assert!(rendered.contains("tint = [10, 20, 30, 180]"), "{rendered}");
    assert!(rendered.contains("color = [ 200,100, 50 ]"), "{rendered}");
    assert!(rendered.contains("top_left = \"#112233\""), "{rendered}");
    let reparsed = VeilaConfig::parse(&rendered).expect("reparse colors");
    assert_eq!(
        reparsed.values().background.as_ref().unwrap().color,
        Some(Color::Array(vec![24, 30, 42]))
    );
    assert_eq!(
        reparsed
            .values()
            .visuals
            .as_ref()
            .unwrap()
            .palette
            .as_ref()
            .unwrap()
            .pending,
        Some(Color::Array(vec![1, 2, 3, 4]))
    );

    let mut changed = reparsed.values().clone();
    changed.background.as_mut().unwrap().color = Some(Color::String("#010203".to_owned()));
    changed.background.as_mut().unwrap().tint = Some(Color::Array(vec![1, 2, 3]));
    let rendered = apply(&reparsed, &changed).expect("apply changed colors");
    assert!(rendered.contains("color = \"#010203\""), "{rendered}");
    assert!(rendered.contains("tint = [1, 2, 3]"), "{rendered}");
    assert!(rendered.contains("custom_blob = \"keep\""), "{rendered}");
    let reparsed = VeilaConfig::parse(&rendered).expect("reparse changed colors");
    let background = reparsed.values().background.as_ref().unwrap();
    assert_eq!(background.color, Some(Color::String("#010203".to_owned())));
    assert_eq!(background.tint, Some(Color::Array(vec![1, 2, 3])));
}

#[test]
fn color_parse_text_accepts_strings_arrays_and_rejects_bad_syntax() {
    assert_eq!(
        Color::parse_text("[24, 30, 42]").expect("array"),
        Color::Array(vec![24, 30, 42])
    );
    assert_eq!(
        Color::parse_text("#aabbcc").expect("hex"),
        Color::String("#aabbcc".to_owned())
    );
    assert_eq!(
        Color::parse_text("rgba(1, 2, 3, 50%)").expect("rgba"),
        Color::String("rgba(1, 2, 3, 50%)".to_owned())
    );
    for invalid in [
        "#12345",
        "#GGGGGG",
        "rgb(256, 0, 0)",
        "rgba(1, 2, 3, 1.5)",
        "[1, 2]",
        "[1, 2, 3, 4, 5]",
        "[1, 2, 256]",
        "[1.0, 2, 3]",
        "#123456\u{7}",
    ] {
        assert!(
            Color::parse_text(invalid).is_err(),
            "accepted invalid color {invalid}"
        );
    }
    assert!(Color::parse_string("#123456\u{7}").is_err());
}

#[test]
fn invalid_colors_and_array_shapes_are_rejected() {
    let cases = [
        "\"#12345\"",
        "\"#1234567\"",
        "\"#GGGGGG\"",
        "\"rgb(256, 0, 0)\"",
        "\"rgb(1, 2)\"",
        "\"rgba(1, 2, 3, 1.5)\"",
        "\"rgba(1, 2, 3, 101%)\"",
        "\"rgba(1, 2, 3, nan)\"",
        "\"rgba(1, 2, 3, inf)\"",
        "\"rgba(1, 2, 3, 101.5%)\"",
        "[1, 2]",
        "[1, 2, 3, 4, 5]",
        "[1, 2, 256]",
        "[1, 2, -1]",
        "[1.0, 2, 3]",
        "[\"1\", 2, 3]",
    ];
    for value in cases {
        let source = format!("[background]\ncolor = {value}\n");
        let result = VeilaConfig::parse(source);
        assert!(result.is_err(), "accepted invalid color {value}");
        assert!(matches!(result, Err(Error::Invalid(_))));
    }
}

#[test]
fn apply_rejects_invalid_color_values() {
    let config = VeilaConfig::parse("").expect("parse empty");
    for color in [
        Color::String("#12345".to_owned()),
        Color::String("rgba(1, 2, 3, 1.5)".to_owned()),
        Color::Array(vec![1, 2]),
        Color::Array(vec![1, 2, 3, 4, 5]),
    ] {
        let mut values = VeilaValues::default();
        values.background.get_or_insert_with(Default::default).color = Some(color.clone());
        let error = apply(&config, &values).expect_err("invalid color applies");
        assert!(matches!(error, Error::Invalid(_)), "{color}: {error}");
    }
}

#[test]
fn accepts_all_closed_enum_values() {
    for (header, field, values) in ENUM_CASES {
        for value in *values {
            let source = format!("{header}\n{field} = \"{value}\"\n");
            let config = VeilaConfig::parse(&source)
                .unwrap_or_else(|error| panic!("{header} {field}={value}: {error}"));
            let rendered = apply(&config, config.values())
                .unwrap_or_else(|error| panic!("apply {header} {field}={value}: {error}"));
            assert_eq!(rendered, source);
        }
    }
}

#[test]
fn rejects_invalid_closed_enum_values() {
    for (header, field, _) in ENUM_CASES {
        let source = format!("{header}\n{field} = \"bogus\"\n");
        let result = VeilaConfig::parse(source);
        let error = result.expect_err("invalid enum accepted");
        assert!(
            matches!(error, Error::Invalid(_)),
            "{header} {field}: {error}"
        );
        let message = error.to_string();
        assert!(
            message.contains("expected one of"),
            "{header} {field}: {message}"
        );
    }
}

#[test]
fn apply_rejects_invalid_closed_enum_values() {
    #[allow(clippy::type_complexity)]
    let cases: Vec<(&str, Box<dyn Fn(&mut VeilaValues)>)> = vec![
        (
            "background.mode",
            Box::new(|values| {
                values.background.get_or_insert_with(Default::default).mode =
                    Some("bogus".to_owned());
            }),
        ),
        (
            "background.scaling",
            Box::new(|values| {
                values
                    .background
                    .get_or_insert_with(Default::default)
                    .scaling = Some("bogus".to_owned());
            }),
        ),
        (
            "background.slideshow.order",
            Box::new(|values| {
                values
                    .background
                    .get_or_insert_with(Default::default)
                    .slideshow
                    .get_or_insert_with(Default::default)
                    .order = Some("bogus".to_owned());
            }),
        ),
        (
            "background.slideshow.mode",
            Box::new(|values| {
                values
                    .background
                    .get_or_insert_with(Default::default)
                    .slideshow
                    .get_or_insert_with(Default::default)
                    .mode = Some("bogus".to_owned());
            }),
        ),
        (
            "background.layered.base.mode",
            Box::new(|values| {
                values
                    .background
                    .get_or_insert_with(Default::default)
                    .layered
                    .get_or_insert_with(Default::default)
                    .base
                    .get_or_insert_with(Default::default)
                    .mode = Some("bogus".to_owned());
            }),
        ),
        (
            "weather.unit",
            Box::new(|values| {
                values.weather.get_or_insert_with(Default::default).unit = Some("bogus".to_owned());
            }),
        ),
        (
            "visuals.input.reveal_mode",
            Box::new(|values| {
                values
                    .visuals
                    .get_or_insert_with(Default::default)
                    .input
                    .get_or_insert_with(Default::default)
                    .reveal_mode = Some("bogus".to_owned());
            }),
        ),
        (
            "visuals.input.font_style",
            Box::new(|values| {
                values
                    .visuals
                    .get_or_insert_with(Default::default)
                    .input
                    .get_or_insert_with(Default::default)
                    .font_style = Some("bogus".to_owned());
            }),
        ),
        (
            "visuals.input.halign",
            Box::new(|values| {
                values
                    .visuals
                    .get_or_insert_with(Default::default)
                    .input
                    .get_or_insert_with(Default::default)
                    .position
                    .halign = Some("bogus".to_owned());
            }),
        ),
        (
            "visuals.input.valign",
            Box::new(|values| {
                values
                    .visuals
                    .get_or_insert_with(Default::default)
                    .input
                    .get_or_insert_with(Default::default)
                    .position
                    .valign = Some("bogus".to_owned());
            }),
        ),
        (
            "visuals.clock.style",
            Box::new(|values| {
                values
                    .visuals
                    .get_or_insert_with(Default::default)
                    .clock
                    .get_or_insert_with(Default::default)
                    .style = Some("bogus".to_owned());
            }),
        ),
        (
            "visuals.clock.format",
            Box::new(|values| {
                values
                    .visuals
                    .get_or_insert_with(Default::default)
                    .clock
                    .get_or_insert_with(Default::default)
                    .format = Some("bogus".to_owned());
            }),
        ),
        (
            "visuals.date.format",
            Box::new(|values| {
                values
                    .visuals
                    .get_or_insert_with(Default::default)
                    .date
                    .get_or_insert_with(Default::default)
                    .format = Some("bogus".to_owned());
            }),
        ),
        (
            "visuals.reveal.mode",
            Box::new(|values| {
                values
                    .visuals
                    .get_or_insert_with(Default::default)
                    .reveal
                    .get_or_insert_with(Default::default)
                    .mode = Some("bogus".to_owned());
            }),
        ),
        (
            "visuals.status.mode",
            Box::new(|values| {
                values
                    .visuals
                    .get_or_insert_with(Default::default)
                    .status
                    .get_or_insert_with(Default::default)
                    .mode = Some("bogus".to_owned());
            }),
        ),
        (
            "visuals.backdrop.show_when",
            Box::new(|values| {
                values
                    .visuals
                    .get_or_insert_with(Default::default)
                    .backdrop
                    .push(desktop_settings_model::veila::BackdropVisual {
                        show_when: Some("bogus".to_owned()),
                        ..Default::default()
                    });
            }),
        ),
        (
            "visuals.backdrop.mode",
            Box::new(|values| {
                values
                    .visuals
                    .get_or_insert_with(Default::default)
                    .backdrop
                    .push(desktop_settings_model::veila::BackdropVisual {
                        mode: Some("bogus".to_owned()),
                        ..Default::default()
                    });
            }),
        ),
        (
            "visuals.layer.kind",
            Box::new(|values| {
                values
                    .visuals
                    .get_or_insert_with(Default::default)
                    .layer
                    .push(desktop_settings_model::veila::LayerVisual {
                        kind: Some("bogus".to_owned()),
                        ..Default::default()
                    });
            }),
        ),
        (
            "visuals.outputs.ui_mode",
            Box::new(|values| {
                values
                    .visuals
                    .get_or_insert_with(Default::default)
                    .outputs
                    .get_or_insert_with(Default::default)
                    .ui_mode = Some("bogus".to_owned());
            }),
        ),
    ];
    let config = VeilaConfig::parse("").expect("parse empty");
    for (name, mutate) in cases {
        let mut values = VeilaValues::default();
        mutate(&mut values);
        let error = apply(&config, &values).expect_err("invalid enum applies");
        assert!(matches!(error, Error::Invalid(_)), "{name}: {error}");
        assert!(
            error.to_string().contains("invalid Veila"),
            "{name}: {error}"
        );
    }
}
