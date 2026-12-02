mod common;

use laracards::contracts::Renderer;
use laracards::{ResvgRenderer, TextFitter};

fn fitter() -> TextFitter {
    TextFitter::new(common::font("DejaVuSans-Bold.ttf")).expect("the test font")
}

/// Horizontal ink extent of the dark text drawn by the renderer, as left and right.
fn ink(svg: &str, width: u32) -> (u32, u32) {
    let renderer = ResvgRenderer::new(&[common::font("DejaVuSans-Bold.ttf")], false);
    let image = renderer.render(svg, width, 200).expect("a render");
    let mut extent: Option<(u32, u32)> = None;

    for (x, _, pixel) in image.enumerate_pixels() {
        if pixel[3] > 128 && pixel[0] < 100 {
            extent = Some(extent.map_or((x, x), |(left, right)| (left.min(x), right.max(x))));
        }
    }

    extent.expect("some ink")
}

#[laravel::test]
fn every_line_stays_within_the_column() {
    let fitter = fitter();
    let fit = fitter.fit("MMMMMMMM MMMMMMMM MMMMMMMM", 1040, 3, &[82, 72, 64, 56, 48]);

    assert!(!fit.lines.is_empty());

    for line in &fit.lines {
        assert!(fitter.width(line, fit.size) <= 1040, "{line} is wider than the column");
    }
}

#[laravel::test]
fn it_prefers_the_largest_size_that_fits() {
    let fit = fitter().fit("Corto", 1040, 3, &[82, 72, 64]);

    assert_eq!(fit.size, 82);
    assert_eq!(fit.lines.len(), 1);
}

#[laravel::test]
fn it_never_exceeds_the_line_budget() {
    let fit = fitter().fit(&"palabra ".repeat(80), 1040, 3, &[82, 72, 64, 56, 48]);

    assert!(fit.lines.len() <= 3);
    assert!(fit.lines.last().expect("a last line").ends_with("..."));
    assert_eq!(fit.size, 48);
}

#[laravel::test]
fn empty_text_produces_no_lines() {
    assert!(fitter().fit("   ", 1040, 3, &[82, 48]).lines.is_empty());
}

#[laravel::test]
fn a_wide_word_is_not_given_the_budget_of_a_narrow_one() {
    let fitter = fitter();

    assert!(fitter.width("MMMMMMMM", 40) > fitter.width("IIIIIIII", 40) * 2);
}

#[laravel::test]
fn wide_words_set_smaller_than_narrow_ones_in_the_same_column() {
    let fitter = fitter();
    let wide = fitter.fit("MMMMMMMM MMMMMMMM MMMMMMMM", 1040, 3, &[82, 72, 64, 56, 48]);
    let narrow = fitter.fit("iiiiiiii iiiiiiii iiiiiiii", 1040, 3, &[82, 72, 64, 56, 48]);

    assert!(wide.size < narrow.size || wide.lines.len() > narrow.lines.len());
}

#[laravel::test]
fn a_word_wider_than_the_line_is_broken_by_character() {
    let fitter = fitter();
    let lines = fitter.wrap(&"M".repeat(40), 300, 40);

    assert!(lines.len() > 1);

    for line in &lines {
        assert!(fitter.width(line, 40) <= 300);
    }

    assert_eq!(lines.concat(), "M".repeat(40));
}

#[laravel::test]
fn width_grows_with_the_size() {
    let fitter = fitter();

    assert!(fitter.width("Laracards", 80) > fitter.width("Laracards", 40));
    assert_eq!(fitter.width("", 40), 0);
}

#[laravel::test]
fn metrics_reach_above_and_below_the_baseline() {
    let metrics = fitter().metrics(100);

    assert!((65..=80).contains(&metrics.ascent), "ascent was {}", metrics.ascent);
    assert!((15..=30).contains(&metrics.descent), "descent was {}", metrics.descent);
}

#[laravel::test]
fn the_measured_width_is_the_width_the_renderer_draws() {
    let fitter = fitter();

    for (text, size) in [
        ("Laracards", 64),
        ("Por que un agente de IA es mas que un modelo", 36),
        ("MMMM WWWW", 80),
    ] {
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="1400" height="200"><rect width="1400" height="200" fill="#fff"/><text x="20" y="120" font-family="DejaVu Sans" font-weight="700" font-size="{size}" fill="#000">{text}</text></svg>"##
        );
        let (left, right) = ink(&svg, 1400);
        let drawn = f64::from(right - left);
        let measured = f64::from(fitter.width(text, size));

        // The ink stops short of the advance by the side bearings of the first and last glyph.
        let tolerance = f64::from(size) * 0.16 + measured * 0.01;

        assert!(
            (measured - drawn).abs() <= tolerance,
            "{text:?} at {size}: measured {measured}px, drawn {drawn}px"
        );
    }
}
