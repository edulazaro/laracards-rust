mod common;

use std::path::Path;
use std::sync::Arc;

use image::RgbaImage;
use laracards::contracts::Renderer;
use laracards::{Align, Card, FitRule, Highlight, LaracardsServiceProvider, RenderFailed, Stack, TemplateConfig};
use laravel::testing::prelude::*;
use serde_json::json;

use common::{post, write_png};

fn og() -> Application {
    common::configure(LaracardsServiceProvider::new(), |config| {
        config
            .templates
            .insert("og".to_owned(), og_template(FitRule::new().baseline(300)));
    })
    .create()
}

fn og_template(title: FitRule) -> TemplateConfig {
    TemplateConfig::new("og.png").fit(
        "title",
        title
            .x(600)
            .max_width(1000)
            .sizes([44])
            .line_height(1.2)
            .color("#ffffff")
            .align(Align::Center),
    )
}

fn og_stack() -> Application {
    common::configure(LaracardsServiceProvider::new(), |config| {
        config.templates.insert(
            "og".to_owned(),
            og_template(FitRule::new())
                .fit(
                    "subtitle",
                    FitRule::new()
                        .x(600)
                        .max_width(1000)
                        .max_lines(1)
                        .sizes([26])
                        .line_height(1.0)
                        .color("#ffffff")
                        .align(Align::Center),
                )
                .stack(Stack::new(["title", "subtitle"]).center_y(315).gap(34)),
        );
    })
    .create()
}

fn og_unplaced() -> Application {
    common::configure(LaracardsServiceProvider::new(), |config| {
        config.templates.insert("og".to_owned(), og_template(FitRule::new()));
    })
    .create()
}

fn og_left() -> Application {
    common::configure(LaracardsServiceProvider::new(), |config| {
        config.templates.insert(
            "og".to_owned(),
            og_template(FitRule::new().baseline(300)).fit(
                "title",
                FitRule::new()
                    .x(100)
                    .max_width(1000)
                    .sizes([44])
                    .line_height(1.2)
                    .baseline(300)
                    .color("#ffffff"),
            ),
        );
    })
    .create()
}

fn og_right() -> Application {
    common::configure(LaracardsServiceProvider::new(), |config| {
        config.templates.insert(
            "og".to_owned(),
            og_template(FitRule::new().baseline(300)).fit(
                "title",
                FitRule::new()
                    .x(1100)
                    .max_width(1000)
                    .sizes([44])
                    .line_height(1.2)
                    .baseline(300)
                    .color("#ffffff")
                    .align(Align::Right),
            ),
        );
    })
    .create()
}

fn og_highlighted() -> Application {
    common::configure(LaracardsServiceProvider::new(), |config| {
        config.templates.insert(
            "og".to_owned(),
            og_template(
                FitRule::new()
                    .baseline(300)
                    .highlight(Highlight::padded(12, 6).color("#ff0000")),
            ),
        );
    })
    .create()
}

fn og_translucent() -> Application {
    common::configure(LaracardsServiceProvider::new(), |config| {
        config.templates.insert(
            "og".to_owned(),
            TemplateConfig::new("og.png").fit(
                "title",
                FitRule::new()
                    .x(600)
                    .sizes([44])
                    .baseline(300)
                    .color("rgba(255,255,255,0.5)")
                    .align(Align::Center),
            ),
        );
    })
    .create()
}

fn og_overlay() -> Application {
    common::configure(LaracardsServiceProvider::new(), |config| {
        config.templates.insert(
            "og".to_owned(),
            og_template(FitRule::new().baseline(300)).format(laracards::Format::Jpg),
        );
    })
    .create()
}

fn template(color: [u8; 4]) {
    write_png(&common::templates().join("og.png"), 1200, 630, color);
}

async fn generate(data: serde_json::Value) -> laravel::Result<std::path::PathBuf> {
    Ok(Card::make("og-card")
        .template("og")
        .data(data)
        .generate(true)
        .await?
        .expect("a card"))
}

fn rgb(image: &RgbaImage, x: u32, y: u32) -> [u8; 3] {
    let pixel = image.get_pixel(x, y).0;

    [pixel[0], pixel[1], pixel[2]]
}

/// The bounding box of the near-white pixels, which is where the text landed.
fn ink(path: &Path) -> Option<(u32, u32, u32, u32)> {
    let image = image::open(path).expect("a card").to_rgba8();
    let mut found: Option<(u32, u32, u32, u32)> = None;

    for (x, y, pixel) in image.enumerate_pixels() {
        if pixel[0] > 200 && pixel[1] > 200 && pixel[2] > 200 {
            found = Some(match found {
                Some((left, top, right, bottom)) => (left.min(x), top.min(y), right.max(x), bottom.max(y)),
                None => (x, y, x, y),
            });
        }
    }

    found
}

struct Unavailable;

impl Renderer for Unavailable {
    fn render(&self, _: &str, _: u32, _: u32) -> Result<RgbaImage, RenderFailed> {
        panic!("an image template must not reach the renderer");
    }

    fn available(&self) -> bool {
        false
    }
}

#[laravel::test(app = og)]
async fn an_image_template_is_drawn_without_the_renderer(app: Application) -> laravel::Result<()> {
    template([10, 10, 10, 255]);
    app.swap_as(Arc::new(Unavailable) as Arc<dyn Renderer>);

    let path = generate(json!({ "title": "Una tarjeta sin SVG" })).await?;

    assert_eq!(image::guess_format(&std::fs::read(&path)?)?, image::ImageFormat::Png);
    assert_eq!(image::open(&path)?.to_rgba8().dimensions(), (1200, 630));
    assert!(ink(&path).is_some(), "no text was drawn");

    Ok(())
}

#[laravel::test(app = og)]
async fn the_text_is_drawn_in_its_colour_and_centred_on_x(_app: Application) -> laravel::Result<()> {
    template([10, 10, 10, 255]);

    let (left, _, right, _) = ink(&generate(json!({ "title": "Centrado" })).await?).expect("text");

    assert!(
        ((left + right) as f64 / 2.0 - 600.0).abs() <= 4.0,
        "centre was {}",
        (left + right) / 2
    );

    Ok(())
}

#[laravel::test(app = og)]
async fn the_text_sits_on_its_baseline(_app: Application) -> laravel::Result<()> {
    template([10, 10, 10, 255]);

    let (_, top, _, bottom) = ink(&generate(json!({ "title": "HEH" })).await?).expect("text");

    // Capital letters rest on the baseline and reach the cap height above it.
    assert!((298..=302).contains(&bottom), "bottom was {bottom}");
    assert!((255..=275).contains(&top), "top was {top}");

    Ok(())
}

#[laravel::test(app = og_left)]
async fn left_alignment_starts_the_line_at_x(_app: Application) -> laravel::Result<()> {
    template([10, 10, 10, 255]);

    let (left, ..) = ink(&generate(json!({ "title": "Izquierda" })).await?).expect("text");

    assert!((i64::from(left) - 100).abs() <= 6, "left was {left}");

    Ok(())
}

#[laravel::test(app = og_right)]
async fn right_alignment_ends_the_line_at_x(_app: Application) -> laravel::Result<()> {
    template([10, 10, 10, 255]);

    let (_, _, right, _) = ink(&generate(json!({ "title": "Derecha" })).await?).expect("text");

    assert!((i64::from(right) - 1100).abs() <= 6, "right was {right}");

    Ok(())
}

#[laravel::test(app = og_highlighted)]
async fn highlighted_lines_are_drawn_behind_the_text_in_their_colour(_app: Application) -> laravel::Result<()> {
    template([10, 10, 10, 255]);

    let path = generate(json!({ "title": "Resaltado" })).await?;
    let (left, top, _, bottom) = ink(&path).expect("text");
    let card = image::open(&path)?.to_rgba8();
    let middle = (top + bottom) / 2;

    assert_eq!(
        rgb(&card, left - 6, middle),
        [255, 0, 0],
        "The box should reach past the text."
    );
    assert_eq!(
        rgb(&card, left - 40, middle),
        [10, 10, 10],
        "Outside the box the template should show."
    );

    Ok(())
}

#[laravel::test(app = og_stack)]
async fn a_stack_centres_the_whole_group_vertically(_app: Application) -> laravel::Result<()> {
    template([10, 10, 10, 255]);

    let (_, top, _, bottom) = ink(&generate(json!({
        "title": "Un titulo bastante largo que ocupa mas de una linea en la tarjeta de prueba de laracards",
        "subtitle": "Y un subtitulo",
    }))
    .await?)
    .expect("text");

    assert!(
        ((top + bottom) as f64 / 2.0 - 315.0).abs() <= 12.0,
        "the group was centred on {}",
        (top + bottom) / 2
    );

    Ok(())
}

#[laravel::test(app = og_stack)]
async fn an_empty_field_leaves_the_rest_of_the_stack_centred(_app: Application) -> laravel::Result<()> {
    template([10, 10, 10, 255]);

    let (_, top, _, bottom) = ink(&generate(json!({ "title": "Solo titulo" })).await?).expect("text");

    assert!(
        ((top + bottom) as f64 / 2.0 - 315.0).abs() <= 10.0,
        "the title was centred on {}",
        (top + bottom) / 2
    );

    Ok(())
}

#[laravel::test(app = og_unplaced)]
async fn a_block_without_a_baseline_or_stack_is_an_error(_app: Application) {
    template([10, 10, 10, 255]);

    let error = generate(json!({ "title": "Sin posicion" })).await.unwrap_err();

    assert!(error.to_string().contains("needs a 'baseline'"), "{error}");
}

#[laravel::test(app = og_translucent)]
async fn a_translucent_colour_blends_with_the_template(_app: Application) -> laravel::Result<()> {
    template([0, 0, 0, 255]);

    let path = generate(json!({ "title": "I" })).await?;
    let card = image::open(&path)?.to_rgba8();
    let brightest = card.pixels().map(|pixel| pixel[0]).max().unwrap_or(0);

    assert!(
        (120..=135).contains(&brightest),
        "half white over black should be mid grey, got {brightest}"
    );

    Ok(())
}

#[laravel::test(app = og)]
async fn the_card_background_shows_through_a_transparent_template(_app: Application) -> laravel::Result<()> {
    template([0, 0, 0, 0]);

    let photo = common::workspace().join("photo.png");

    write_png(&photo, 400, 200, [200, 30, 30, 255]);

    let path = Card::make("og-card")
        .template("og")
        .data(json!({ "title": "Con fondo" }))
        .background(photo.as_path())
        .generate(true)
        .await?
        .expect("a card");

    assert_eq!(rgb(&image::open(&path)?.to_rgba8(), 5, 5), [200, 30, 30]);

    Ok(())
}

#[laravel::test(app = og)]
async fn a_template_of_another_size_is_covered_not_stretched(_app: Application) -> laravel::Result<()> {
    // A 2:1 image on a 1200x630 card: scaled to the width, the top and bottom are cropped.
    let wide = image::RgbaImage::from_fn(1200, 600, |_, y| {
        if y < 300 {
            image::Rgba([255, 0, 0, 255])
        } else {
            image::Rgba([0, 0, 255, 255])
        }
    });

    wide.save(common::templates().join("og.png"))?;

    let card = image::open(generate(json!({ "title": "" })).await?)?.to_rgba8();

    assert_eq!(card.dimensions(), (1200, 630));
    assert_eq!(rgb(&card, 600, 5), [255, 0, 0]);
    assert_eq!(rgb(&card, 600, 625), [0, 0, 255]);

    Ok(())
}

#[laravel::test(app = og)]
async fn changing_the_template_file_makes_the_card_stale(_app: Application) -> laravel::Result<()> {
    template([10, 10, 10, 255]);

    let card = Card::make("og-card").template("og").data(json!({ "title": "Estable" }));

    assert!(card.generate(false).await?.is_some());
    assert!(card.generate(false).await?.is_none());

    template([20, 20, 20, 255]);

    assert!(card.generate(false).await?.is_some());

    Ok(())
}

#[laravel::test(app = og_overlay)]
async fn it_converts_to_jpg_like_the_svg_path(_app: Application) -> laravel::Result<()> {
    template([10, 10, 10, 255]);

    let path = Card::make("og-card")
        .template("og")
        .data(json!({ "title": "En JPG" }))
        .generate(false)
        .await?
        .expect("a card");

    assert!(path.to_string_lossy().ends_with(".jpg"));
    assert_eq!(image::guess_format(&std::fs::read(&path)?)?, image::ImageFormat::Jpeg);

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn an_svg_template_still_needs_the_renderer(app: Application) {
    app.swap_as(Arc::new(Unavailable) as Arc<dyn Renderer>);

    let error = post("post", "SVG").generate(false).await.unwrap_err();

    assert!(error.to_string().contains("renderer is not available"), "{error}");
}

#[laravel::test]
fn the_config_of_an_image_template_is_part_of_its_fingerprint() {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("fingerprint-{}", std::process::id()));

    std::fs::create_dir_all(&directory).unwrap();
    write_png(&directory.join("og.png"), 4, 4, [1, 2, 3, 255]);
    std::fs::write(directory.join("og.svg"), "<svg xmlns=\"http://www.w3.org/2000/svg\"/>").unwrap();

    let card = Card::make("c").template("og").data(json!({ "title": "x" }));
    let white = TemplateConfig::new("og.png").fit("title", FitRule::new().baseline(10).color("#ffffff"));
    let red = TemplateConfig::new("og.png").fit("title", FitRule::new().baseline(10).color("#ff0000"));
    let format = laracards::Format::Png;
    let fingerprint = |path: &str, template: &TemplateConfig| {
        laracards::CardGenerator::fingerprint(&card, &directory.join(path), template, (1200, 630), format)
    };

    assert_ne!(
        fingerprint("og.png", &white),
        fingerprint("og.png", &red),
        "a colour change must regenerate an image card"
    );

    // An SVG card keeps the fingerprint it would have had without the config: its design is the file.
    let svg_white = TemplateConfig::new("og.svg").fit("title", FitRule::new().color("#ffffff"));
    let svg_red = TemplateConfig::new("og.svg").fit("title", FitRule::new().color("#ff0000"));

    assert_eq!(fingerprint("og.svg", &svg_white), fingerprint("og.svg", &svg_red));
}
