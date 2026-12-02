mod common;

use std::io::Cursor;
use std::sync::Arc;

use laracards::contracts::Background;
use laracards::{Card, LaracardsServiceProvider, LocalBackground, NullBackground, UnsplashBackground};
use laravel::http::client;
use laravel::testing::prelude::*;
use serde_json::json;

use common::{FakeRenderer, post, write_png};

const SEARCH: &str = "api.unsplash.com/search/photos*";
const PHOTO: &str = "images.unsplash.com/*";

fn keyed() -> Application {
    common::configure(LaracardsServiceProvider::new(), |config| {
        config.backgrounds.unsplash.access_key = Some("secret-key".to_owned());
    })
    .create()
}

fn jpeg() -> Vec<u8> {
    let mut bytes = Vec::new();

    image::RgbImage::from_pixel(32, 16, image::Rgb([20, 120, 60]))
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Jpeg)
        .expect("a jpeg");

    bytes
}

fn found() -> serde_json::Value {
    json!({ "results": [{ "urls": { "raw": "https://images.unsplash.com/photo-1?ixid=abc" } }] })
}

fn cached() -> Vec<std::path::PathBuf> {
    std::fs::read_dir(common::workspace().join("backgrounds"))
        .map(|entries| entries.filter_map(Result::ok).map(|entry| entry.path()).collect())
        .unwrap_or_default()
}

#[laravel::test]
async fn no_background_resolves_to_nothing() -> laravel::Result<()> {
    assert_eq!(NullBackground.resolve().await?, None);
    assert_eq!(NullBackground.fingerprint(), "none");

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn a_local_background_resolves_to_its_file(_app: Application) -> laravel::Result<()> {
    let path = common::workspace().join("photo.png");

    write_png(&path, 4, 4, [1, 2, 3, 255]);

    assert_eq!(LocalBackground::new(&path).resolve().await?, Some(path));
    assert_eq!(LocalBackground::new("/does/not/exist.png").resolve().await?, None);
    assert_eq!(
        LocalBackground::new("/does/not/exist.png").fingerprint(),
        "local:missing"
    );

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn a_background_whose_bytes_changed_changes_the_fingerprint(_app: Application) {
    let path = common::workspace().join("photo.png");

    write_png(&path, 4, 4, [1, 2, 3, 255]);

    let before = LocalBackground::new(&path).fingerprint();

    write_png(&path, 8, 8, [1, 2, 3, 255]);

    let after = LocalBackground::new(&path).fingerprint();

    assert!(before.starts_with("local:") && before.len() == "local:".len() + 16);
    assert_ne!(before, after);
}

#[laravel::test(app = common::plain)]
async fn the_same_content_yields_the_same_fingerprint_and_a_background_changes_it(_app: Application) {
    let photo = common::workspace().join("photo.png");

    write_png(&photo, 4, 4, [1, 2, 3, 255]);

    assert_eq!(post("a", "T").fingerprint(), post("a", "T").fingerprint());
    assert_ne!(
        post("a", "T").fingerprint(),
        post("a", "T").background(photo.as_path()).fingerprint()
    );
    assert_ne!(
        post("a", "T").fingerprint(),
        post("a", "U").fingerprint(),
        "the title is part of the fingerprint"
    );
    assert_eq!(
        post("a", "T").fingerprint(),
        post("a", "T").background(None::<&str>).fingerprint(),
        "None is no background, like the default"
    );
}

#[laravel::test(app = common::plain)]
async fn a_background_takes_a_path_or_a_driver(app: Application) -> laravel::Result<()> {
    let renderer = FakeRenderer::install(&app);
    let photo = common::workspace().join("photo.png");

    write_png(&photo, 4, 4, [1, 2, 3, 255]);

    post("path", "T").background(photo.clone()).generate(false).await?;
    assert!(renderer.last_svg().contains("data:image/png;base64,"));

    post("driver", "T")
        .background(LocalBackground::new(&photo))
        .generate(false)
        .await?;
    assert!(renderer.last_svg().contains("data:image/png;base64,"));

    post("shared", "T")
        .background(Arc::new(LocalBackground::new(&photo)) as Arc<dyn Background>)
        .generate(false)
        .await?;
    assert!(renderer.last_svg().contains("data:image/png;base64,"));

    post("none", "T").background(NullBackground).generate(false).await?;
    assert!(!renderer.last_svg().contains("data:"));

    Ok(())
}

#[laravel::test(app = keyed)]
async fn unsplash_downloads_a_photo_once_and_caches_it(_app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with(SEARCH, found())
        .with(PHOTO, client::response().body(jpeg()));
    let background = UnsplashBackground::new("mountain fog");

    let first = background.resolve().await?.expect("a photo");

    assert!(first.is_file());
    assert_eq!(first.extension().and_then(|extension| extension.to_str()), Some("jpg"));
    assert_eq!(image::open(&first)?.to_rgb8().dimensions(), (32, 16));
    http.assert_sent_count(2);

    let second = UnsplashBackground::new("mountain fog").resolve().await?;

    assert_eq!(second, Some(first));
    http.assert_sent_count(2);

    Ok(())
}

#[laravel::test(app = keyed)]
async fn unsplash_asks_for_what_the_card_needs(_app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with(SEARCH, found())
        .with(PHOTO, client::response().body(jpeg()));

    UnsplashBackground::new("mountain fog")
        .orientation("portrait")
        .resolve()
        .await?;

    http.assert_sent(|request| {
        request.url().contains("query=mountain")
            && request.url().contains("orientation=portrait")
            && request.url().contains("per_page=1")
            && request.has_header("authorization", "Client-ID secret-key")
            && request.has_header("accept-version", "v1")
    });
    http.assert_sent(|request| {
        request
            .url()
            .starts_with("https://images.unsplash.com/photo-1?ixid=abc&w=1600&q=80&fm=jpg&fit=max")
    });

    Ok(())
}

#[laravel::test(app = keyed)]
async fn the_fingerprint_is_the_cache_key_and_needs_no_network(_app: Application) {
    let http = client::fake();

    let landscape = UnsplashBackground::new("mountain fog").fingerprint();

    assert!(landscape.starts_with("unsplash:") && landscape.len() == "unsplash:".len() + 20);
    assert_eq!(landscape, UnsplashBackground::new("mountain fog").fingerprint());
    assert_ne!(
        landscape,
        UnsplashBackground::new("mountain fog")
            .orientation("portrait")
            .fingerprint()
    );
    assert_ne!(landscape, UnsplashBackground::new("sea").fingerprint());
    http.assert_nothing_sent();
}

#[laravel::test(app = common::plain)]
async fn without_an_access_key_there_is_no_background_and_no_request(_app: Application) -> laravel::Result<()> {
    let http = client::fake();

    assert_eq!(UnsplashBackground::new("mountain fog").resolve().await?, None);
    http.assert_nothing_sent();
    assert!(cached().is_empty());

    Ok(())
}

#[laravel::test(app = common::plain)]
async fn an_access_key_can_be_given_to_the_driver(_app: Application) -> laravel::Result<()> {
    let _http = client::fake()
        .with(SEARCH, found())
        .with(PHOTO, client::response().body(jpeg()));

    assert!(
        UnsplashBackground::new("sea")
            .access_key("another")
            .resolve()
            .await?
            .is_some()
    );

    Ok(())
}

#[laravel::test(app = keyed)]
async fn a_failed_search_means_no_background(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(SEARCH, 500);

    assert_eq!(UnsplashBackground::new("mountain fog").resolve().await?, None);
    assert!(cached().is_empty());

    Ok(())
}

#[laravel::test(app = keyed)]
async fn a_search_without_results_means_no_background(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with(SEARCH, json!({ "results": [] }));

    assert_eq!(UnsplashBackground::new("zzzz").resolve().await?, None);
    http.assert_sent_count(1);

    Ok(())
}

#[laravel::test(app = keyed)]
async fn a_failed_download_is_not_cached_so_the_next_run_tries_again(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(SEARCH, found()).with(PHOTO, 404);

    assert_eq!(UnsplashBackground::new("mountain fog").resolve().await?, None);
    assert!(cached().is_empty());

    Ok(())
}

#[laravel::test(app = keyed)]
async fn a_card_can_ask_for_an_unsplash_photo(app: Application) -> laravel::Result<()> {
    let renderer = FakeRenderer::install(&app);
    let _http = client::fake()
        .with(SEARCH, found())
        .with(PHOTO, client::response().body(jpeg()));

    Card::make("post")
        .template("post")
        .data(json!({ "title": "T" }))
        .unsplash("mountain fog")
        .generate(false)
        .await?;

    assert!(renderer.last_svg().contains("data:image/jpeg;base64,"));

    Ok(())
}

#[laravel::test(app = keyed)]
async fn a_connection_that_fails_is_an_error(_app: Application) {
    let _http = client::fake().with(SEARCH, client::failed_connection());

    assert!(UnsplashBackground::new("mountain fog").resolve().await.is_err());
}
