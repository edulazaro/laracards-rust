mod common;

use image::RgbaImage;
use laracards::contracts::Renderer;
use laracards::{Align, Card, FitRule, Highlight, LaracardsServiceProvider, ResvgRenderer, TemplateConfig};
use laravel::testing::prelude::*;

use common::{post, write_png, write_template};

const TITLE: &str = "Por qué un agente de IA es mucho más que llamar a un modelo";

fn open(path: &std::path::Path) -> RgbaImage {
    image::open(path).expect("a card").to_rgba8()
}

fn pixel(image: &RgbaImage, x: u32, y: u32) -> [u8; 4] {
    image.get_pixel(x, y).0
}

/// How many pixels in a region are close to a colour.
fn count(image: &RgbaImage, region: (u32, u32, u32, u32), color: [u8; 3], tolerance: i32) -> usize {
    let (left, top, right, bottom) = region;
    let mut found = 0;

    for y in top..bottom {
        for x in left..right {
            let pixel = image.get_pixel(x, y).0;

            if (0..3).all(|channel| (i32::from(pixel[channel]) - i32::from(color[channel])).abs() <= tolerance) {
                found += 1;
            }
        }
    }

    found
}

fn highlighted() -> Application {
    common::configure(LaracardsServiceProvider::new(), |config| {
        config.templates.insert(
            "bars".to_owned(),
            TemplateConfig::new("bars.svg").fit(
                "title",
                FitRule::new()
                    .x(600)
                    .max_width(1000)
                    .sizes([80, 70, 60])
                    .line_height(1.45)
                    .baseline(150)
                    .align(Align::Center)
                    .highlight(Highlight::padded(12, 10)),
            ),
        );
    })
    .create()
}

fn square() -> Application {
    common::configure(LaracardsServiceProvider::new(), |config| {
        config.templates.get_mut("post").expect("post").width = Some(1080);
        config.templates.get_mut("post").expect("post").height = Some(1080);
    })
    .create()
}

#[laravel::test(app = common::plain)]
async fn the_example_template_renders_end_to_end(_app: Application) -> laravel::Result<()> {
    let path = post("post", TITLE).generate(false).await?.expect("a card");
    let card = open(&path);

    assert_eq!(card.dimensions(), (1200, 630));

    // The base colour under a dark scrim.
    assert!(
        pixel(&card, 5, 5)[..3].iter().all(|channel| *channel < 20),
        "{:?}",
        pixel(&card, 5, 5)
    );

    // The headline is white and sits in the column.
    assert!(
        count(&card, (80, 150, 1120, 440), [255, 255, 255], 12) > 800,
        "the title was not drawn"
    );

    // The category and the rule are the accent.
    assert!(
        count(&card, (80, 225, 330, 250), [234, 179, 8], 30) > 30,
        "the category was not drawn"
    );
    assert!(
        count(&card, (80, 553, 140, 558), [234, 179, 8], 30) > 100,
        "the rule was not drawn"
    );

    // Nothing white runs off the right of the column.
    assert_eq!(count(&card, (1130, 150, 1200, 440), [255, 255, 255], 12), 0);

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn the_background_photo_shows_under_the_scrim(_app: Application) -> laravel::Result<()> {
    let photo = common::workspace().join("photo.png");

    write_png(&photo, 600, 315, [200, 30, 30, 255]);

    let path = post("photo", TITLE)
        .background(photo.as_path())
        .generate(false)
        .await?
        .expect("a card");
    let card = open(&path);
    let corner = pixel(&card, 1190, 5);

    assert!(
        corner[0] > 60 && corner[0] > corner[1] * 3,
        "the photo is not behind the scrim: {corner:?}"
    );

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn a_jpeg_background_is_embedded_and_drawn(_app: Application) -> laravel::Result<()> {
    let photo = common::workspace().join("photo.jpg");

    image::RgbImage::from_pixel(300, 160, image::Rgb([20, 20, 220])).save(&photo)?;

    let path = post("jpeg", TITLE)
        .background(photo.as_path())
        .generate(false)
        .await?
        .expect("a card");
    let corner = pixel(&open(&path), 1190, 5);

    assert!(corner[2] > 60 && corner[2] > corner[0] * 3, "{corner:?}");

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn hostile_titles_still_render(_app: Application) -> laravel::Result<()> {
    let path = post("hostile", r#"Deudas & "recargos" <urgente> d'impago"#)
        .generate(false)
        .await?
        .expect("a card");

    assert!(count(&open(&path), (80, 150, 1120, 440), [255, 255, 255], 12) > 300);

    Ok(())
}

#[laravel::test(app = highlighted)]
async fn highlighted_lines_are_bars_behind_the_text(_app: Application) -> laravel::Result<()> {
    write_template(
        "bars.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="630" viewBox="0 0 1200 630">
  <rect width="1200" height="630" fill="#101010"/>
  <g fill="#2563eb">{{title_highlights}}</g>
  <text x="600" y="{{title_baseline}}" text-anchor="middle" font-family="DejaVu Sans" font-weight="700" font-size="{{title_font_size}}" fill="#ffffff">{{title_tspans}}</text>
</svg>"##,
    );

    let path = Card::make("bars")
        .template("bars")
        .data(serde_json::json!({ "title": "Marker pen" }))
        .generate(false)
        .await?
        .expect("a card");
    let card = open(&path);

    // One line: the bar is as wide as the text plus 12 on each side, so it reaches past the glyphs and
    // not past the padding.
    let blue = [37, 99, 235];
    let blues = count(&card, (0, 0, 1200, 630), blue, 6);

    assert!(blues > 5_000, "no bar was drawn");
    assert!(
        count(&card, (0, 0, 1200, 630), [255, 255, 255], 12) > 500,
        "no text on top of the bar"
    );

    let (mut left, mut right) = (u32::MAX, 0);

    for y in 0..630 {
        for x in 0..1200 {
            let p = pixel(&card, x, y);

            if (0..3).all(|channel| (i32::from(p[channel]) - i32::from(blue[channel])).abs() <= 6) {
                left = left.min(x);
                right = right.max(x);
            }
        }
    }

    let fitter = laracards::TextFitter::new(common::font("DejaVuSans-Bold.ttf"))?;
    let size = 80;
    let width = fitter.width("Marker pen", size);

    assert_eq!(i64::from(right - left + 1), i64::from(width) + 24);
    assert!(
        ((left + right) as i32 / 2 - 600).abs() <= 1,
        "the bar is not centred on x"
    );

    Ok(())
}

#[laravel::test(app = square)]
async fn a_template_of_another_size_is_stretched_to_it(_app: Application) -> laravel::Result<()> {
    let path = post("square", TITLE).generate(false).await?.expect("a card");

    assert_eq!(open(&path).dimensions(), (1080, 1080));

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn webp_and_jpeg_come_out_of_a_real_render(_app: Application) -> laravel::Result<()> {
    let jpg = post("a", TITLE)
        .output(common::out().join("a.jpg"))
        .generate(false)
        .await?
        .expect("a card");
    let webp = post("b", TITLE)
        .output(common::out().join("b.webp"))
        .generate(false)
        .await?
        .expect("a card");

    assert_eq!(image::guess_format(&std::fs::read(&jpg)?)?, image::ImageFormat::Jpeg);
    assert_eq!(image::guess_format(&std::fs::read(&webp)?)?, image::ImageFormat::WebP);
    assert_eq!(open(&jpg).dimensions(), (1200, 630));
    assert_eq!(open(&webp).dimensions(), (1200, 630));
    assert!(count(&open(&jpg), (80, 150, 1120, 440), [255, 255, 255], 30) > 300);

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn a_broken_svg_is_a_render_failure_and_writes_nothing(_app: Application) {
    write_template("post.svg", "<svg><unclosed>");

    let error = post("broken", TITLE).generate(false).await.unwrap_err();

    assert!(error.to_string().contains("failed to parse"), "{error}");
    assert!(!common::out().join("broken.png").exists());
}

#[laravel::test]
fn generic_families_fall_back_to_the_first_font_file() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="100"><rect width="400" height="100" fill="#fff"/><text x="10" y="70" font-family="-apple-system, Helvetica, Arial, sans-serif" font-size="60" fill="#000">Hola</text></svg>"##;
    let with_font = ResvgRenderer::new(&[common::font("DejaVuSans-Bold.ttf")], false)
        .render(svg, 400, 100)
        .unwrap();
    let without = ResvgRenderer::new(&[], false).render(svg, 400, 100).unwrap();

    assert!(
        count(&with_font, (0, 0, 400, 100), [0, 0, 0], 40) > 300,
        "no text with a font file"
    );
    assert_eq!(
        count(&without, (0, 0, 400, 100), [0, 0, 0], 40),
        0,
        "text without any font"
    );
}

#[laravel::test]
fn a_font_file_that_does_not_exist_is_skipped() {
    let renderer = ResvgRenderer::new(&["/does/not/exist.ttf".into()], false);
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" fill="#fff"/></svg>"##;

    assert_eq!(renderer.render(svg, 10, 10).unwrap().dimensions(), (10, 10));
}
