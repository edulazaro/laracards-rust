mod common;

use std::sync::Arc;

use async_trait::async_trait;
use image::RgbaImage;
use laracards::contracts::{CardSource, Renderer};
use laracards::{Card, FitRule, LaracardsServiceProvider, RenderFailed, TemplateConfig};
use laravel::testing::prelude::*;
use serde_json::json;

use common::{Cards, FakeRenderer, post, write_png};

fn registered() -> Application {
    common::configure(
        LaracardsServiceProvider::new()
            .source("post", Cards(vec![post("hello", "Hello"), post("world", "World")]))
            .source("page", Cards(vec![post("about", "About")])),
        |_| {},
    )
    .create()
}

fn with_a_broken_card() -> Application {
    common::configure(
        LaracardsServiceProvider::new().source(
            "post",
            Cards(vec![
                post("fine", "Fine"),
                post("broken", "Broken").template("nope"),
                post("also-fine", "Also fine"),
            ]),
        ),
        |_| {},
    )
    .create()
}

fn with_a_missing_photo() -> Application {
    common::configure(
        LaracardsServiceProvider::new().source(
            "post",
            Cards(vec![
                post("fine", "Fine"),
                post("lost", "Lost").background("/does/not/exist.png"),
            ]),
        ),
        |_| {},
    )
    .create()
}

fn only_images() -> Application {
    common::configure(
        LaracardsServiceProvider::new().source(
            "og",
            Cards(vec![
                Card::make("og-card")
                    .template("og")
                    .data(json!({ "title": "Sin binario" })),
            ]),
        ),
        |config| {
            config.templates.clear();
            config.templates.insert(
                "og".to_owned(),
                TemplateConfig::new("og.png").fit("title", FitRule::new().x(80).sizes([44]).baseline(300)),
            );
        },
    )
    .create()
}

struct Unavailable;

impl Renderer for Unavailable {
    fn render(&self, _: &str, _: u32, _: u32) -> Result<RgbaImage, RenderFailed> {
        Err(RenderFailed::new("unavailable"))
    }

    fn available(&self) -> bool {
        false
    }
}

#[laravel::test(app = registered)]
async fn it_generates_every_card_of_every_source(app: Application) {
    FakeRenderer::install(&app);

    app.command("cards:generate")
        .await
        .assert_successful()
        .assert_output_contains("post")
        .assert_output_contains("page")
        .assert_output_contains("[OK]")
        .assert_output_contains("hello")
        .assert_output_contains("about")
        .assert_output_contains("Generated 3, skipped 0, failed 0.");

    for key in ["hello", "world", "about"] {
        assert!(
            common::out().join(format!("{key}.png")).is_file(),
            "{key}.png was not written"
        );
    }

    assert!(
        common::workspace().join("manifest.json").is_file(),
        "the manifest was not saved"
    );
}

#[laravel::test(app = registered)]
async fn a_second_run_skips_what_did_not_change(app: Application) {
    let renderer = FakeRenderer::install(&app);

    app.command("cards:generate").await.assert_successful();
    app.command("cards:generate")
        .await
        .assert_successful()
        .assert_output_contains("[SKIP]")
        .assert_output_contains("up to date")
        .assert_output_contains("Generated 0, skipped 3, failed 0.");

    assert_eq!(renderer.count(), 3);
}

#[laravel::test(app = registered)]
async fn force_regenerates_everything(app: Application) {
    let renderer = FakeRenderer::install(&app);

    app.command("cards:generate").await.assert_successful();
    app.command("cards:generate --force")
        .await
        .assert_successful()
        .assert_output_contains("Generated 3, skipped 0, failed 0.");

    assert_eq!(renderer.count(), 6);
}

#[laravel::test(app = registered)]
async fn a_dry_run_lists_the_cards_and_writes_nothing(app: Application) {
    let renderer = FakeRenderer::install(&app);

    app.command("cards:generate --dry-run")
        .await
        .assert_successful()
        .assert_output_contains("[DRY]")
        .assert_output_contains("hello")
        .assert_output_contains("Generated 0, skipped 0, failed 0.");

    assert_eq!(renderer.count(), 0);
    assert!(!common::out().exists());
    assert!(!common::workspace().join("manifest.json").exists());
}

#[laravel::test(app = registered)]
async fn only_limits_the_run_to_some_cards(app: Application) {
    FakeRenderer::install(&app);

    app.command("cards:generate --only=world --only=about")
        .await
        .assert_successful()
        .assert_output_contains("Generated 2, skipped 0, failed 0.");

    assert!(!common::out().join("hello.png").exists());
    assert!(common::out().join("world.png").is_file());
    assert!(common::out().join("about.png").is_file());
}

#[laravel::test(app = registered)]
async fn source_limits_the_run_to_some_sources(app: Application) {
    FakeRenderer::install(&app);

    app.command("cards:generate --source=page")
        .await
        .assert_successful()
        .assert_output_contains("Generated 1, skipped 0, failed 0.")
        .assert_output_missing("hello");

    assert!(common::out().join("about.png").is_file());
    assert!(!common::out().join("hello.png").exists());
}

#[laravel::test(app = registered)]
async fn a_source_that_does_not_exist_runs_nothing(app: Application) {
    app.command("cards:generate --source=nope")
        .await
        .assert_successful()
        .assert_error_output_contains("No card sources registered");
}

#[laravel::test(app = with_a_broken_card)]
async fn a_card_that_fails_does_not_stop_the_others(app: Application) {
    FakeRenderer::install(&app);

    app.command("cards:generate")
        .await
        .assert_failed()
        .assert_output_contains("[FAIL]")
        .assert_output_contains("broken")
        .assert_output_contains("template 'nope' is not configured")
        .assert_output_contains("Generated 2, skipped 0, failed 1.");

    assert!(common::out().join("fine.png").is_file());
    assert!(common::out().join("also-fine.png").is_file());
}

#[laravel::test(app = with_a_missing_photo)]
async fn a_background_that_does_not_exist_fails_its_card(app: Application) {
    FakeRenderer::install(&app);

    app.command("cards:generate")
        .await
        .assert_failed()
        .assert_output_contains("[FAIL]  lost - Laracards: the background '/does/not/exist.png' does not exist.")
        .assert_output_contains("Generated 1, skipped 0, failed 1.");

    assert!(common::out().join("fine.png").is_file());
    assert!(!common::out().join("lost.png").exists());
}

#[laravel::test(app = common::plain)]
async fn without_sources_it_says_so_and_succeeds(app: Application) {
    app.command("cards:generate")
        .await
        .assert_successful()
        .assert_error_output_contains("No card sources registered");
}

#[laravel::test(app = common::plain)]
async fn another_package_registers_its_cards_at_runtime(app: Application) -> laravel::Result<()> {
    FakeRenderer::install(&app);

    laracards::source("larablog", Cards(vec![post("larablog:blog:es:1", "Hola")])).await?;

    app.command("cards:generate")
        .await
        .assert_successful()
        .assert_output_contains("larablog")
        .assert_output_contains("Generated 1, skipped 0, failed 0.");

    assert!(common::out().join("larablog:blog:es:1.png").is_file());

    Ok(())
}

#[laravel::test(app = registered)]
async fn registering_a_name_again_replaces_the_source(app: Application) -> laravel::Result<()> {
    FakeRenderer::install(&app);

    laracards::source("page", Cards(vec![post("contact", "Contact")])).await?;

    let names: Vec<String> = laracards::sources().await?.into_iter().map(|(name, _)| name).collect();

    assert_eq!(names, ["post", "page"]);

    app.command("cards:generate --source=page").await.assert_successful();

    assert!(common::out().join("contact.png").is_file());
    assert!(!common::out().join("about.png").exists());

    Ok(())
}

struct Failing;

#[async_trait]
impl CardSource for Failing {
    async fn cards(&self) -> laravel::Result<Vec<Card>> {
        Err(laravel::Error::msg("the database is down"))
    }
}

#[laravel::test(app = common::plain)]
async fn a_source_that_cannot_read_its_content_fails_the_command(app: Application) -> laravel::Result<()> {
    laracards::source("posts", Failing).await?;

    app.command("cards:generate").await.assert_failed();

    Ok(())
}

#[laravel::test(app = only_images)]
async fn it_runs_without_a_renderer_when_every_template_is_an_image(app: Application) {
    write_png(&common::templates().join("og.png"), 1200, 630, [10, 10, 10, 255]);
    app.swap_as(Arc::new(Unavailable) as Arc<dyn Renderer>);

    app.command("cards:generate")
        .await
        .assert_successful()
        .assert_output_contains("Generated 1, skipped 0, failed 0.");
}

#[laravel::test(app = registered)]
async fn it_stops_up_front_when_an_svg_template_has_no_renderer(app: Application) {
    app.swap_as(Arc::new(Unavailable) as Arc<dyn Renderer>);

    app.command("cards:generate")
        .await
        .assert_failed()
        .assert_error_output_contains("renderer is not available");

    assert!(!common::out().exists());
}

#[laravel::test(app = common::plain)]
async fn the_example_template_can_be_published(app: Application) {
    std::fs::remove_file(common::templates().join("post.svg")).unwrap();

    app.command("laracards:publish").await.assert_successful();

    assert_eq!(
        std::fs::read_to_string(common::templates().join("post.svg")).unwrap(),
        laracards::templates::POST
    );
}

#[laravel::test(app = common::plain)]
async fn publishing_does_not_overwrite_a_template_unless_forced(app: Application) {
    std::fs::write(common::templates().join("post.svg"), "mine").unwrap();

    app.command("laracards:publish")
        .await
        .assert_failed()
        .assert_error_output_contains("already exists");
    assert_eq!(
        std::fs::read_to_string(common::templates().join("post.svg")).unwrap(),
        "mine"
    );

    app.command("laracards:publish --force").await.assert_successful();
    assert_eq!(
        std::fs::read_to_string(common::templates().join("post.svg")).unwrap(),
        laracards::templates::POST
    );
}
