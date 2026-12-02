//! The pieces a card is made of: colour parsing, data URIs, the manifest, template substitution and
//! text fitting.

mod color;
mod data_uri;
mod image_composer;
mod manifest;
mod raster;
mod template;
mod text;
mod text_fitter;

pub use color::{Color, Rgba};
pub use data_uri::DataUri;
pub use image_composer::{ImageComposer, Layer};
pub use manifest::Manifest;
pub use raster::Raster;
pub use template::Template;
pub use text::Text;
pub use text_fitter::{Fit, Metrics, TextFitter};
