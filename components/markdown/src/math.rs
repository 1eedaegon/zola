//! Rendering of the math found in Markdown to MathML, when the site is built.
//!
//! Browsers display MathML natively, so pages need no script, stylesheet or font to show math.

use std::sync::LazyLock;

use config::MathEngine;
use errors::Error;
use math_core::{LatexToMathML, MathCoreConfig};
use pulldown_cmark::Event;

static LATEX: LazyLock<LatexToMathML> = LazyLock::new(|| {
    LatexToMathML::new(MathCoreConfig::default(), Vec::new())
        .expect("there are no custom macros that could fail to parse")
});

/// Replaces every math event by the MathML it renders to.
///
/// Returns one error per formula that could not be rendered. Their events are left as they are.
pub(crate) fn render_events(events: &mut [Event], engine: MathEngine) -> Vec<Error> {
    match engine {
        // The parser was not looking for math: there is nothing to render
        MathEngine::None => Vec::new(),
        MathEngine::Latex => render_latex(events),
        MathEngine::Typst => render_typst(events),
    }
}

/// All the formulas are converted together, so that equations are numbered and references
/// resolved across the whole content.
fn render_latex(events: &mut [Event]) -> Vec<Error> {
    let (indices, formulas): (Vec<usize>, Vec<(&str, math_core::MathDisplay)>) = events
        .iter()
        .enumerate()
        .filter_map(|(index, event)| match event {
            Event::InlineMath(source) => {
                Some((index, (source.as_ref(), math_core::MathDisplay::Inline)))
            }
            Event::DisplayMath(source) => {
                Some((index, (source.as_ref(), math_core::MathDisplay::Block)))
            }
            _ => None,
        })
        .unzip();
    if formulas.is_empty() {
        return Vec::new();
    }

    let mut rendered = Vec::with_capacity(formulas.len());
    let mut errors = Vec::new();
    let results = LATEX.convert_all(&formulas);
    for ((index, (source, _)), result) in indices.into_iter().zip(&formulas).zip(results) {
        match result {
            Ok(converted) => rendered.push((index, converted.mathml)),
            Err(err) => {
                errors.push(Error::msg(format!("Failed to render LaTeX math `{source}`: {err}")))
            }
        }
    }

    for (index, mathml) in rendered {
        events[index] = Event::InlineHtml(mathml.into());
    }
    errors
}

/// Each formula is converted on its own by typml, which has Typst's parser and its conversion
/// of math to MathML without the rest of the compiler. A formula cannot read files.
fn render_typst(events: &mut [Event]) -> Vec<Error> {
    let mut errors = Vec::new();
    for event in events.iter_mut() {
        let (source, display) = match event {
            Event::InlineMath(source) => (source, typml::MathDisplay::Inline),
            Event::DisplayMath(source) => (source, typml::MathDisplay::Block),
            _ => continue,
        };
        match typml::to_mathml(source, display) {
            Ok(mathml) => *event = Event::InlineHtml(mathml.into()),
            Err(err) => {
                errors.push(Error::msg(format!("Failed to render Typst math `{source}`: {err}")))
            }
        }
    }
    errors
}
