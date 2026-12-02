#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use image::{Rgba, RgbaImage};
use laracards::contracts::{CardSource, Renderer};
use laracards::{Card, LaracardsConfig, LaracardsServiceProvider, RenderFailed};
use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;

static WORKSPACES: AtomicUsize = AtomicUsize::new(0);

/// The directory the tests of this application write to: templates, output and the manifest.
pub fn workspace() -> PathBuf {
    let manifest = LaracardsConfig::current().paths.manifest;

    Path::new(&manifest).parent().expect("a workspace").to_path_buf()
}

pub fn templates() -> PathBuf {
    workspace().join("templates")
}

pub fn out() -> PathBuf {
    workspace().join("out")
}

/// A test font, kept in `tests/fonts` and never published with the crate.
pub fn font(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fonts").join(name)
}

/// A fresh directory with the example template in it.
fn fresh_workspace() -> PathBuf {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "laracards-{}-{}",
        std::process::id(),
        WORKSPACES.fetch_add(1, Ordering::SeqCst)
    ));

    std::fs::create_dir_all(directory.join("templates")).expect("a templates directory");
    std::fs::write(directory.join("templates/post.svg"), laracards::templates::POST).expect("the example template");

    directory
}

/// An application with the package registered, drawing into a workspace of its own with the test fonts
/// and no system fonts, so a render is the same on every machine.
pub fn configure(
    provider: LaracardsServiceProvider,
    tweak: impl Fn(&mut LaracardsConfig) + Send + Sync + 'static,
) -> ApplicationBuilder {
    let directory = fresh_workspace();
    let base = directory.to_string_lossy().to_string();

    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("APP_BASE_PATH", &base)
        .with_providers(move |providers| {
            providers.add(provider.clone());
        })
        .with_config(move |config, _| {
            let laracards = config.section_mut::<LaracardsConfig>();

            laracards.paths.templates = directory.join("templates").to_string_lossy().to_string();
            laracards.paths.output = directory.join("out").to_string_lossy().to_string();
            laracards.paths.manifest = directory.join("manifest.json").to_string_lossy().to_string();
            laracards.backgrounds.unsplash.cache = directory.join("backgrounds").to_string_lossy().to_string();
            laracards.fonts.insert(
                "default".to_owned(),
                font("DejaVuSans-Bold.ttf").to_string_lossy().to_string(),
            );
            laracards.fonts.insert(
                "mono".to_owned(),
                font("DejaVuSansMono-Bold.ttf").to_string_lossy().to_string(),
            );
            laracards.renderers.resvg.system_fonts = false;

            tweak(laracards);
        })
}

pub fn plain() -> Application {
    configure(LaracardsServiceProvider::new(), |_| {}).create()
}

/// Captures the composed SVG instead of drawing it.
#[derive(Default)]
pub struct FakeRenderer {
    pub calls: Mutex<Vec<(String, u32, u32)>>,
}

impl FakeRenderer {
    pub fn install(app: &Application) -> Arc<Self> {
        let fake = Arc::new(Self::default());

        app.swap_as(Arc::clone(&fake) as Arc<dyn Renderer>);

        fake
    }

    pub fn count(&self) -> usize {
        self.calls.lock().unwrap_or_else(PoisonError::into_inner).len()
    }

    pub fn last_svg(&self) -> String {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .last()
            .map(|call| call.0.clone())
            .unwrap_or_default()
    }

    pub fn last_size(&self) -> (u32, u32) {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .last()
            .map_or((0, 0), |call| (call.1, call.2))
    }
}

impl Renderer for FakeRenderer {
    fn render(&self, svg: &str, width: u32, height: u32) -> Result<RgbaImage, RenderFailed> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((svg.to_owned(), width, height));

        Ok(RgbaImage::from_pixel(width, height, Rgba([10, 10, 10, 255])))
    }
}

/// A source that hands back the cards it was built with.
pub struct Cards(pub Vec<Card>);

#[async_trait]
impl CardSource for Cards {
    async fn cards(&self) -> laravel::Result<Vec<Card>> {
        Ok(self.0.clone())
    }
}

/// A post card, as the PHP tests build it.
pub fn post(key: &str, title: &str) -> Card {
    Card::make(key).template("post").data(serde_json::json!({
        "category_label": "DESARROLLO",
        "title": title,
        "author_name": "Edu Lazaro",
        "date_formatted": "7 de agosto, 2026",
        "brand_label": "ANDORRADEV.COM",
    }))
}

pub fn write_template(name: &str, contents: &str) {
    std::fs::write(templates().join(name), contents).expect("a template");
}

/// A solid PNG on disk, used as a photo or an image template.
pub fn write_png(path: &Path, width: u32, height: u32, color: [u8; 4]) {
    RgbaImage::from_pixel(width, height, Rgba(color))
        .save(path)
        .expect("a png");
}
