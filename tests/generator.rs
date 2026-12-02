mod common;

use laracards::config::Format;
use laracards::{Align, Anchor, Card, FitRule, Highlight, LaracardsServiceProvider, TemplateConfig, TextFitter};
use laravel::testing::prelude::*;
use serde_json::json;

use common::{FakeRenderer, post, write_png, write_template};

const TITLE: &str = "Por qué un agente de IA es mucho más que llamar a un modelo";

fn app_with(tweak: impl Fn(&mut TemplateConfig) + Send + Sync + 'static) -> Application {
    common::configure(LaracardsServiceProvider::new(), move |config| {
        let template = config.templates.get_mut("post").expect("the post template");

        tweak(template);
    })
    .create()
}

fn bottom_anchored() -> Application {
    app_with(|template| {
        *template = TemplateConfig::new("post.svg").fit(
            "title",
            FitRule::new()
                .x(88)
                .max_width(900)
                .sizes([64])
                .line_height(1.16)
                .anchor(Anchor::Bottom)
                .baseline(450),
        );
    })
}

fn with_bottom() -> Application {
    app_with(|template| {
        *template = TemplateConfig::new("post.svg").fit(
            "title",
            FitRule::new().max_width(900).sizes([60]).line_height(1.2).baseline(300),
        );
    })
}

fn highlighted() -> Application {
    app_with(|template| {
        *template = TemplateConfig::new("post.svg").fit(
            "title",
            FitRule::new()
                .x(600)
                .max_width(900)
                .sizes([60])
                .line_height(1.5)
                .baseline(200)
                .align(Align::Center)
                .highlight(Highlight::padded(10, 6)),
        );
    })
}

fn highlighted_lines() -> Application {
    app_with(|template| {
        *template = TemplateConfig::new("post.svg").fit(
            "title",
            FitRule::new()
                .max_width(500)
                .max_lines(4)
                .sizes([40])
                .line_height(1.5)
                .baseline(200)
                .highlight(Highlight::default()),
        );
    })
}

fn square() -> Application {
    app_with(|template| {
        template.width = Some(1080);
        template.height = Some(1080);
    })
}

fn jpeg() -> Application {
    app_with(|template| template.format = Some(Format::Jpg))
}

#[laravel::test(app = common::plain)]
async fn it_writes_the_card_at_the_configured_size(app: Application) -> laravel::Result<()> {
    let renderer = FakeRenderer::install(&app);
    let path = post("post", TITLE).generate(false).await?.expect("a card");

    assert!(path.is_file());
    assert_eq!(renderer.last_size(), (1200, 630));
    assert_eq!(image::open(&path).unwrap().to_rgba8().dimensions(), (1200, 630));
    assert_eq!(path, common::out().join("post.png"));

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn the_composed_svg_is_well_formed_even_with_hostile_titles(app: Application) -> laravel::Result<()> {
    let renderer = FakeRenderer::install(&app);

    post("post", r#"Deudas & "recargos" <urgente> d'impago"#)
        .generate(false)
        .await?;

    resvg::usvg::Tree::from_str(&renderer.last_svg(), &resvg::usvg::Options::default()).expect("a well-formed SVG");

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn the_title_is_split_into_tspans_with_a_fitted_size(app: Application) -> laravel::Result<()> {
    let renderer = FakeRenderer::install(&app);

    post("post", TITLE).generate(false).await?;

    let svg = renderer.last_svg();

    assert!(svg.contains(r#"<tspan x="80" dy="0">"#));
    assert!(svg.matches("<tspan").count() > 1);
    assert!(!svg.contains("{{title_font_size}}"));

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn the_fitted_lines_are_measured_with_the_configured_font(app: Application) -> laravel::Result<()> {
    let renderer = FakeRenderer::install(&app);

    post(
        "post",
        &"Indemnizaciones millonarias por incumplimiento de contrato ".repeat(2),
    )
    .generate(false)
    .await?;

    let svg = renderer.last_svg();
    let fitter = TextFitter::new(common::font("DejaVuSans-Bold.ttf"))?;
    let size: i32 = svg
        .split("font-weight=\"800\" font-size=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .and_then(|size| size.parse().ok())
        .expect("a font size");

    assert!([82, 72, 64, 56, 48].contains(&size));

    for line in svg.split("<tspan").skip(1) {
        let text = line
            .split('>')
            .nth(1)
            .and_then(|rest| rest.split('<').next())
            .unwrap_or_default();

        assert!(fitter.width(text, size) <= 1040, "{text:?} overflows the column");
    }

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn no_whitespace_sits_between_lines_to_push_centred_text_aside(app: Application) -> laravel::Result<()> {
    let renderer = FakeRenderer::install(&app);

    post("post", TITLE).generate(false).await?;

    let svg = renderer.last_svg();

    assert!(svg.matches("<tspan").count() > 1);
    assert!(svg.contains("</tspan><tspan"));

    for gap in svg.split("</tspan>").skip(1) {
        assert!(
            !gap.trim_start().starts_with("<tspan") || gap.starts_with("<tspan"),
            "whitespace between two tspans"
        );
    }

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn the_background_is_embedded_as_a_data_uri(app: Application) -> laravel::Result<()> {
    let renderer = FakeRenderer::install(&app);
    let photo = common::workspace().join("photo.png");

    write_png(&photo, 8, 8, [10, 200, 10, 255]);
    post("post", TITLE).background(photo.as_path()).generate(false).await?;

    let svg = renderer.last_svg();

    assert!(svg.contains(r#"href="data:image/png;base64,"#));
    assert!(svg.contains("<image"));

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn without_a_background_nothing_is_left_behind(app: Application) -> laravel::Result<()> {
    let renderer = FakeRenderer::install(&app);

    post("post", TITLE).generate(false).await?;

    let svg = renderer.last_svg();

    assert!(!svg.contains("__BACKGROUND_URI__"));
    assert!(!svg.contains("base64"));
    // An <image> with an empty href makes a renderer abort: no source means no element at all.
    assert!(!svg.contains(r#"href="""#));
    assert!(!svg.contains("<image"));

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn a_missing_background_file_fails_the_card(app: Application) -> laravel::Result<()> {
    let renderer = FakeRenderer::install(&app);

    let error = post("post", TITLE)
        .background("/does/not/exist.png")
        .generate(false)
        .await
        .expect_err("a background that does not exist must not be skipped");

    assert_eq!(
        error.to_string(),
        "Laracards: the background '/does/not/exist.png' does not exist."
    );
    assert_eq!(renderer.count(), 0);

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn fields_outside_the_fit_rules_fill_their_placeholders_escaped(app: Application) -> laravel::Result<()> {
    let renderer = FakeRenderer::install(&app);

    Card::make("post")
        .data(json!({ "title": "x", "author_name": "Edu <Lazaro>", "date_formatted": 2026, "category_label": null }))
        .generate(false)
        .await?;

    let svg = renderer.last_svg();

    assert!(svg.contains("Edu &lt;Lazaro&gt;  ·  2026"));
    assert!(!svg.contains("{{"));

    Ok(())
}

#[laravel::test(app = bottom_anchored)]
async fn a_bottom_anchored_title_keeps_its_last_line_on_the_same_rule(app: Application) -> laravel::Result<()> {
    let renderer = FakeRenderer::install(&app);

    write_template(
        "post.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg"><text y="{{title_baseline}}">{{title_tspans}}</text></svg>"#,
    );

    let dy = (64.0_f64 * 1.16).round() as i32;

    post("short", "Corto").generate(false).await?;
    assert!(renderer.last_svg().contains(r#"y="450""#));

    post("long", &"palabra ".repeat(12)).generate(false).await?;

    let lines = renderer.last_svg().matches("<tspan").count() as i32;

    assert!(lines > 1);
    assert!(
        renderer
            .last_svg()
            .contains(&format!(r#"y="{}""#, 450 - (lines - 1) * dy))
    );

    Ok(())
}

#[laravel::test(app = with_bottom)]
async fn it_exposes_where_a_fitted_block_ends(app: Application) -> laravel::Result<()> {
    let renderer = FakeRenderer::install(&app);

    write_template(
        "post.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg"><text y="{{title_baseline}}">{{title_tspans}}</text><text y="{{title_bottom}}">x</text></svg>"#,
    );

    post("short", "Corto").generate(false).await?;
    assert!(renderer.last_svg().contains(r#"y="300""#));

    post("long", &"palabra ".repeat(14)).generate(false).await?;

    let lines = renderer.last_svg().matches("<tspan").count() as i32;

    assert!(lines > 1);
    assert!(renderer.last_svg().contains(r#"y="300""#));
    assert!(
        renderer
            .last_svg()
            .contains(&format!(r#"y="{}""#, 300 + (lines - 1) * 72))
    );

    Ok(())
}

#[laravel::test(app = highlighted)]
async fn a_highlighted_line_gets_a_box_as_wide_as_its_text(app: Application) -> laravel::Result<()> {
    let renderer = FakeRenderer::install(&app);

    write_template(
        "post.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg"><g fill="#f00">{{title_highlights}}</g><text y="{{title_baseline}}" text-anchor="middle">{{title_tspans}}</text></svg>"##,
    );

    post("post", "Corto").generate(false).await?;

    let fitter = TextFitter::new(common::font("DejaVuSans-Bold.ttf"))?;
    let width = fitter.width("Corto", 60);
    let metrics = fitter.metrics(60);

    assert!(renderer.last_svg().contains(&format!(
        r#"<rect x="{}" y="{}" width="{}" height="{}"/>"#,
        600 - width / 2 - 10,
        200 - metrics.ascent - 6,
        width + 20,
        metrics.ascent + metrics.descent + 12,
    )));

    Ok(())
}

#[laravel::test(app = highlighted_lines)]
async fn every_line_gets_its_own_box_one_line_apart(app: Application) -> laravel::Result<()> {
    let renderer = FakeRenderer::install(&app);

    write_template(
        "post.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg"><g>{{title_highlights}}</g><text y="{{title_baseline}}">{{title_tspans}}</text></svg>"#,
    );

    post("post", &"palabra ".repeat(8)).generate(false).await?;

    let svg = renderer.last_svg();
    let boxes: Vec<(i32, i32, i32)> = svg
        .split("<rect ")
        .skip(1)
        .map(|rect| {
            let attribute = |name: &str| -> i32 {
                rect.split(&format!("{name}=\""))
                    .nth(1)
                    .and_then(|rest| rest.split('"').next())
                    .and_then(|value| value.parse().ok())
                    .expect("an attribute")
            };

            (attribute("x"), attribute("y"), attribute("width"))
        })
        .collect();

    assert!(boxes.len() > 1);

    // The line height is 60 and the boxes are 60 apart: a 1.5 line height at 40px.
    let ys: Vec<i32> = boxes.iter().map(|(_, y, _)| *y).collect();

    for pair in ys.windows(2) {
        assert_eq!(pair[1] - pair[0], 60);
    }

    assert_eq!(boxes[0].0, 70, "the first box starts one padding before x = 80");

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn without_a_highlight_rule_there_are_no_boxes(app: Application) -> laravel::Result<()> {
    let renderer = FakeRenderer::install(&app);

    write_template(
        "post.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg"><text>{{title_tspans}}</text></svg>"#,
    );
    post("post", TITLE).generate(false).await?;

    assert!(!renderer.last_svg().contains("<rect"));

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn editing_the_template_makes_every_card_stale(app: Application) -> laravel::Result<()> {
    FakeRenderer::install(&app);

    assert!(post("post", TITLE).generate(false).await?.is_some());
    assert!(post("post", TITLE).generate(false).await?.is_none());

    let template = common::templates().join("post.svg");

    std::fs::write(
        &template,
        std::fs::read_to_string(&template)?.replace("#eab308", "#ff0000"),
    )?;

    assert!(
        post("post", TITLE).generate(false).await?.is_some(),
        "A card must regenerate when the template it is drawn with changes."
    );

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn an_unchanged_card_is_not_rendered_twice(app: Application) -> laravel::Result<()> {
    let renderer = FakeRenderer::install(&app);

    assert!(post("post", TITLE).generate(false).await?.is_some());
    assert!(post("post", TITLE).generate(false).await?.is_none());
    assert_eq!(renderer.count(), 1);

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn moving_the_publish_date_regenerates_the_card(app: Application) -> laravel::Result<()> {
    let renderer = FakeRenderer::install(&app);

    post("post", TITLE).generate(false).await?;

    let moved = post("post", TITLE).data(json!({ "date_formatted": "9 de agosto, 2026" }));

    assert!(
        moved.generate(false).await?.is_some(),
        "A card with the date printed on it must regenerate when the date moves."
    );
    assert_eq!(renderer.count(), 2);

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn a_deleted_card_is_generated_again(app: Application) -> laravel::Result<()> {
    FakeRenderer::install(&app);

    let path = post("post", TITLE).generate(false).await?.expect("a card");

    std::fs::remove_file(path)?;

    assert!(post("post", TITLE).generate(false).await?.is_some());

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn force_rerenders_an_unchanged_card(app: Application) -> laravel::Result<()> {
    let renderer = FakeRenderer::install(&app);

    post("post", TITLE).generate(false).await?;
    post("post", TITLE).generate(true).await?;

    assert_eq!(renderer.count(), 2);

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn an_unknown_template_fails_loudly(_app: Application) {
    let error = post("post", TITLE).template("nope").generate(false).await.unwrap_err();

    assert!(
        error.to_string().contains("template 'nope' is not configured"),
        "{error}"
    );
}

#[laravel::test(app = common::plain)]
async fn an_unknown_font_fails_loudly(_app: Application) {
    let error = TextFitter::new("/does/not/exist.ttf").err().expect("an error");

    assert!(error.to_string().contains("font file not found"));
}

#[laravel::test(app = square)]
async fn a_template_can_override_the_global_size(app: Application) -> laravel::Result<()> {
    let renderer = FakeRenderer::install(&app);

    post("post", TITLE).generate(false).await?;

    assert_eq!(renderer.last_size(), (1080, 1080));

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn without_an_override_the_global_size_applies(app: Application) -> laravel::Result<()> {
    let renderer = FakeRenderer::install(&app);

    post("post", TITLE).generate(false).await?;

    assert_eq!(renderer.last_size(), (1200, 630));

    Ok(())
}

#[laravel::test(app = jpeg)]
async fn the_default_output_extension_follows_the_template_format(app: Application) -> laravel::Result<()> {
    FakeRenderer::install(&app);

    let path = post("post", TITLE).generate(false).await?.expect("a card");

    assert_eq!(path, common::out().join("post.jpg"));
    assert_eq!(
        image::guess_format(&std::fs::read(&path)?).unwrap(),
        image::ImageFormat::Jpeg
    );

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn png_is_the_default(_app: Application) {
    assert_eq!(post("post", TITLE).output_path(), common::out().join("post.png"));
}

#[laravel::test(app = common::plain)]
async fn an_explicit_extension_decides_the_format(app: Application) -> laravel::Result<()> {
    FakeRenderer::install(&app);

    let jpg = common::out().join("explicit.jpg");
    let webp = common::out().join("explicit.webp");

    post("a", TITLE).output(&jpg).generate(false).await?;
    post("b", TITLE).output(&webp).generate(false).await?;

    assert_eq!(
        image::guess_format(&std::fs::read(&jpg)?).unwrap(),
        image::ImageFormat::Jpeg
    );
    assert_eq!(
        image::guess_format(&std::fs::read(&webp)?).unwrap(),
        image::ImageFormat::WebP
    );

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn a_key_with_a_colon_is_a_valid_file_name(app: Application) -> laravel::Result<()> {
    FakeRenderer::install(&app);

    let path = post("larablog:blog:es:1", TITLE)
        .generate(false)
        .await?
        .expect("a card");

    assert!(path.ends_with("larablog:blog:es:1.png"));
    assert!(path.is_file());

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn changing_the_geometry_makes_the_card_stale(app: Application) -> laravel::Result<()> {
    FakeRenderer::install(&app);

    let card = post("post", TITLE).output(common::out().join("fixed.png"));

    assert!(card.generate(false).await?.is_some());
    assert!(card.generate(false).await?.is_none());

    let jpg = card.clone().output(common::out().join("fixed.jpg"));

    assert!(
        jpg.generate(false).await?.is_some(),
        "A new format has to be drawn again."
    );

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn the_manifest_survives_between_runs(app: Application) -> laravel::Result<()> {
    FakeRenderer::install(&app);

    post("post", TITLE).generate(false).await?;
    laracards::generator().await?.manifest().save()?;

    let saved = std::fs::read_to_string(common::workspace().join("manifest.json"))?;

    assert!(saved.contains("\"post\""));

    Ok(())
}
