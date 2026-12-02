mod common;

use laracards::{Anchor, Card, Format, LaracardsConfig, LaracardsServiceProvider};
use laravel::testing::prelude::*;
use serde_json::json;

fn keyed_by_the_environment() -> Application {
    common::configure(LaracardsServiceProvider::new(), |_| {})
        .with_env("UNSPLASH_ACCESS_KEY", "from-the-environment")
        .create()
}

#[laravel::test]
fn data_merges_and_later_values_win() {
    let card = Card::make("post")
        .data(json!({ "title": "One", "date": "today" }))
        .data(json!({ "title": "Two" }));

    assert_eq!(card.scalar("title"), "Two");
    assert_eq!(card.scalar("date"), "today");
}

#[laravel::test]
fn data_that_is_not_an_object_is_ignored() {
    let card = Card::make("post")
        .data(json!({ "title": "One" }))
        .data(json!(["a", "b"]))
        .data(json!("text"));

    assert_eq!(card.payload().len(), 1);
}

#[laravel::test]
fn scalars_are_cast_like_php_casts_them() {
    let card = Card::make("post").data(json!({
        "text": "Hola",
        "int": 7,
        "float": 1.5,
        "yes": true,
        "no": false,
        "nothing": null,
        "list": [1, 2],
    }));

    assert_eq!(card.scalar("text"), "Hola");
    assert_eq!(card.scalar("int"), "7");
    assert_eq!(card.scalar("float"), "1.5");
    assert_eq!(card.scalar("yes"), "1");
    assert_eq!(card.scalar("no"), "");
    assert_eq!(card.scalar("nothing"), "");
    assert_eq!(card.scalar("list"), "");
    assert_eq!(card.scalar("missing"), "");
}

#[laravel::test]
fn a_card_uses_the_post_template_unless_told_otherwise() {
    assert_eq!(Card::make("post").template_name(), "post");
    assert_eq!(Card::make("post").template("og").template_name(), "og");
    assert_eq!(Card::make("some-key").key(), "some-key");
}

#[laravel::test(app = common::plain)]
async fn the_output_path_defaults_to_the_configured_directory(_app: Application) {
    assert_eq!(Card::make("post").output_path(), common::out().join("post.png"));
    assert_eq!(
        Card::make("post")
            .output(common::out().join("elsewhere.jpg"))
            .output_path(),
        common::out().join("elsewhere.jpg")
    );
}

#[laravel::test(app = common::plain)]
async fn the_package_defaults_are_the_ones_of_the_php_config(_app: Application) {
    let config = LaracardsConfig::current();

    assert_eq!((config.width, config.height), (1200, 630));
    assert_eq!(config.format, Format::Png);
    assert_eq!(config.quality, 85);
    assert!(config.backgrounds.unsplash.access_key.is_none());
    assert!(config.renderers.resvg.font_files.is_empty());

    let title = &config.templates["post"].fit[0].1;

    assert_eq!(config.templates["post"].file, "post.svg");
    assert_eq!(config.templates["post"].fit[0].0, "title");
    assert_eq!((title.x, title.max_width, title.max_lines), (80, 1040, 3));
    assert_eq!(title.sizes, [82, 72, 64, 56, 48]);
    assert_eq!(title.line_height, 1.17);
    assert_eq!((title.anchor, title.baseline), (Anchor::Top, Some(320)));
}

#[laravel::test(app = keyed_by_the_environment)]
async fn the_unsplash_key_comes_from_the_environment(_app: Application) {
    assert_eq!(
        LaracardsConfig::current().backgrounds.unsplash.access_key.as_deref(),
        Some("from-the-environment")
    );
}

#[laravel::test]
fn a_template_keeps_one_rule_per_field_in_the_order_it_was_given() {
    let template = laracards::TemplateConfig::new("a.svg")
        .fit("title", laracards::FitRule::new().x(1))
        .fit("subtitle", laracards::FitRule::new().x(2))
        .fit("title", laracards::FitRule::new().x(3));

    assert_eq!(
        template
            .fit
            .iter()
            .map(|(name, rule)| (name.as_str(), rule.x))
            .collect::<Vec<_>>(),
        [("title", 3), ("subtitle", 2)]
    );
}

#[laravel::test]
fn relative_paths_start_at_the_base_path() {
    use std::path::Path;

    assert_eq!(
        LaracardsConfig::resolve(Path::new("/app"), "public/img"),
        Path::new("/app/public/img")
    );
    assert_eq!(
        LaracardsConfig::resolve(Path::new("/app"), "/var/cards"),
        Path::new("/var/cards")
    );
}
