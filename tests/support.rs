mod common;

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use base64::Engine;
use laracards::config::Format;
use laracards::{Color, DataUri, Manifest, Raster, Template, Text};

fn scratch(name: &str) -> std::path::PathBuf {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("support-{}-{name}", std::process::id()));

    std::fs::create_dir_all(&directory).expect("a directory");

    directory
}

#[laravel::test]
fn hex_notations() {
    assert_eq!(Color::parse("#fff").unwrap(), [255, 255, 255, 255]);
    assert_eq!(Color::parse("#A3E635").unwrap(), [163, 230, 53, 255]);
    assert_eq!(Color::parse("#00000000").unwrap(), [0, 0, 0, 0]);
}

#[laravel::test]
fn rgb_and_rgba() {
    assert_eq!(Color::parse("rgb(12, 34, 56)").unwrap(), [12, 34, 56, 255]);
    assert_eq!(Color::parse("rgba(255, 255, 255, 0.9)").unwrap(), [255, 255, 255, 230]);
    assert_eq!(Color::parse("rgba(255,255,255,0.45)").unwrap(), [255, 255, 255, 115]);
}

#[laravel::test]
fn an_unknown_notation_is_rejected() {
    let error = Color::parse("white").unwrap_err();

    assert!(error.to_string().contains("unsupported colour [white]"));
    assert!(Color::parse("#ggg").is_err());
    assert!(Color::parse("rgb(1,2)").is_err());
}

#[laravel::test]
fn markup_characters_are_escaped() {
    assert_eq!(
        Text::escape(r#"Deudas & "recargos" <urgente> d'impago"#),
        "Deudas &amp; &quot;recargos&quot; &lt;urgente&gt; d&apos;impago"
    );
}

#[laravel::test]
fn a_missing_file_has_no_data_uri() {
    assert_eq!(DataUri::from_file(Some(Path::new("/does/not/exist.png"))), None);
    assert_eq!(DataUri::from_file(None), None);
}

#[laravel::test]
fn a_data_uri_carries_the_file_and_its_mime_type() {
    let path = scratch("data-uri").join("image.png");

    common::write_png(&path, 2, 2, [1, 2, 3, 255]);

    let uri = DataUri::from_file(Some(&path)).expect("a data uri");
    let encoded = uri.strip_prefix("data:image/png;base64,").expect("a png data uri");

    assert_eq!(
        base64::engine::general_purpose::STANDARD.decode(encoded).unwrap(),
        std::fs::read(&path).unwrap()
    );
}

fn fill(template: &str, data: &[(&str, &str)]) -> String {
    static FILES: AtomicUsize = AtomicUsize::new(0);

    let path = scratch("template").join(format!("{}.svg", FILES.fetch_add(1, Ordering::SeqCst)));

    std::fs::write(&path, template).expect("a template");

    Template::new(&path).unwrap().render(data.iter().copied()).unwrap()
}

#[laravel::test]
fn both_placeholder_styles_are_replaced() {
    let svg = fill(
        r#"<a>{{title}}</a><image href="__LOGO_URI__"/>"#,
        &[("title", "Hola"), ("logo_uri", "data:image/png;base64,AAA")],
    );

    assert!(svg.contains("<a>Hola</a>"));
    assert!(svg.contains(r#"href="data:image/png;base64,AAA""#));
}

#[laravel::test]
fn placeholders_that_were_never_filled_are_stripped() {
    let svg = fill(
        r#"<a>{{title}}</a><b>{{missing}}</b><c href="__ALSO_MISSING__"/>"#,
        &[("title", "Hola")],
    );

    assert_eq!(svg, r#"<a>Hola</a><b></b><c href=""/>"#);
}

#[laravel::test]
fn a_section_is_kept_when_its_key_has_a_value() {
    assert_eq!(
        fill(
            r#"{{#logo_uri}}<image href="__LOGO_URI__"/>{{/logo_uri}}"#,
            &[("logo_uri", "data:image/png;base64,AAA")]
        ),
        r#"<image href="data:image/png;base64,AAA"/>"#
    );
}

#[laravel::test]
fn a_section_is_dropped_when_its_key_is_empty_or_missing() {
    let template = r#"<a/>{{#logo_uri}}<image href="__LOGO_URI__"/>{{/logo_uri}}<b/>"#;

    assert_eq!(fill(template, &[("logo_uri", "")]), "<a/><b/>");
    assert_eq!(fill(template, &[("logo_uri", "  ")]), "<a/><b/>");
    assert_eq!(fill(template, &[]), "<a/><b/>");
}

#[laravel::test]
fn a_multiline_section_is_dropped_whole() {
    let svg = fill(
        "<a/>{{#bg}}\n  <g>\n    <image href=\"__BG__\"/>\n  </g>\n{{/bg}}<b/>",
        &[("bg", "")],
    );

    assert!(!svg.contains("<image"));
    assert!(!svg.contains("<g>"));
}

#[laravel::test]
fn a_section_without_its_closing_tag_is_left_for_the_cleanup() {
    assert_eq!(fill("<a/>{{#open}}<b/>", &[("open", "x")]), "<a/><b/>");
}

#[laravel::test]
fn text_with_non_ascii_characters_survives() {
    assert_eq!(
        fill("<a>{{title}}</a> {{gone}} ñ", &[("title", "Por qué")]),
        "<a>Por qué</a>  ñ"
    );
}

#[laravel::test]
fn a_template_that_is_absent_fails_loudly() {
    let error = Template::new("/does/not/exist.svg").err().expect("an error");

    assert!(error.to_string().contains("template not found"));
}

#[laravel::test]
fn a_card_with_no_output_file_is_stale() {
    let directory = scratch("manifest-missing");

    assert!(Manifest::new(directory.join("manifest.json")).is_stale("post", "abc", &directory.join("missing.png")));
}

#[laravel::test]
fn an_unchanged_card_is_not_stale() {
    let directory = scratch("manifest-unchanged");
    let output = directory.join("post.png");

    std::fs::write(&output, "x").unwrap();

    let manifest = Manifest::new(directory.join("manifest.json"));

    manifest.put("post", "abc");
    manifest.save().unwrap();

    assert!(!Manifest::new(directory.join("manifest.json")).is_stale("post", "abc", &output));
}

#[laravel::test]
fn a_changed_fingerprint_makes_an_existing_card_stale() {
    let directory = scratch("manifest-changed");
    let output = directory.join("post.png");

    std::fs::write(&output, "x").unwrap();

    let manifest = Manifest::new(directory.join("manifest.json"));

    manifest.put("post", "abc");
    manifest.save().unwrap();

    assert!(Manifest::new(directory.join("manifest.json")).is_stale("post", "def", &output));
}

#[laravel::test]
fn a_manifest_nobody_touched_writes_nothing() {
    let directory = scratch("manifest-untouched");

    Manifest::new(directory.join("nested/manifest.json")).save().unwrap();

    assert!(!directory.join("nested").exists());
}

#[laravel::test]
fn a_format_name_or_an_extension_is_normalised() {
    assert_eq!(Raster::normalise(Some("PNG")), Some(Format::Png));
    assert_eq!(Raster::normalise(Some("jpeg")), Some(Format::Jpg));
    assert_eq!(Raster::normalise(Some(" jpg ")), Some(Format::Jpg));
    assert_eq!(Raster::normalise(Some("webp")), Some(Format::Webp));
    assert_eq!(Raster::normalise(Some("gif")), None);
    assert_eq!(Raster::normalise(None), None);
}

#[laravel::test]
fn each_format_is_written_and_read_back() {
    let directory = scratch("raster");
    let image = image::RgbaImage::from_pixel(40, 20, image::Rgba([200, 30, 30, 255]));

    for (format, name, expected) in [
        (Format::Png, "a.png", image::ImageFormat::Png),
        (Format::Jpg, "a.jpg", image::ImageFormat::Jpeg),
        (Format::Webp, "a.webp", image::ImageFormat::WebP),
    ] {
        let target = directory.join(name);

        Raster::write(&image, &target, format, 85).unwrap();

        assert_eq!(image::guess_format(&std::fs::read(&target).unwrap()).unwrap(), expected);
        assert_eq!(image::open(&target).unwrap().to_rgba8().dimensions(), (40, 20));
    }
}

#[laravel::test]
fn a_jpeg_is_flattened_onto_white() {
    let target = scratch("raster-flat").join("flat.jpg");

    Raster::write(
        &image::RgbaImage::from_pixel(8, 8, image::Rgba([0, 0, 0, 0])),
        &target,
        Format::Jpg,
        90,
    )
    .unwrap();

    let pixel = image::open(&target).unwrap().to_rgb8().get_pixel(4, 4).0;

    assert!(pixel.iter().all(|channel| *channel > 245), "{pixel:?}");
}

#[laravel::test]
fn an_unwritable_target_is_a_render_failure() {
    let image = image::RgbaImage::new(2, 2);
    let error = Raster::write(&image, Path::new("/does/not/exist/card.png"), Format::Png, 85).unwrap_err();

    assert!(error.to_string().contains("could not write png"));
}
