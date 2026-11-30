//! Rendering of the math found in Markdown to MathML, when the site is built.
//!
//! Browsers display MathML natively, so pages need no script, stylesheet or font to show math.

mod latex;
#[cfg(feature = "typst")]
mod typst;

use config::MathEngine;
use errors::Error;
use pulldown_cmark::Event;

/// A formula found in the Markdown source.
struct Formula<'a> {
    /// What is written between the dollar signs
    source: &'a str,
    /// Whether it is written as `$$…$$` rather than `$…$`
    display: bool,
}

/// The MathML of each formula, or why it could not be rendered, in the order of the formulas.
type Rendered = Vec<Result<String, String>>;

/// Replaces every math event by the MathML it renders to.
///
/// All the formulas are handed to the engine together: it is a lot faster than one by one for
/// Typst, and it lets LaTeX number equations and resolve references across the whole content.
///
/// Returns one error per formula that could not be rendered. Their events are left as they are.
pub(crate) fn render_events(events: &mut [Event], engine: MathEngine) -> Vec<Error> {
    let (language, render): (&str, fn(&[Formula]) -> Rendered) = match engine {
        // The parser was not looking for math: there is nothing to render
        MathEngine::None => return Vec::new(),
        MathEngine::Latex => ("LaTeX", latex::render),
        #[cfg(feature = "typst")]
        MathEngine::Typst => ("Typst", typst::render),
        // Said even when there is no formula: the site is set up for an engine that is missing
        #[cfg(not(feature = "typst"))]
        MathEngine::Typst => {
            return vec![Error::msg(
                "Rendering Typst math requires Zola to be built with the `typst` feature",
            )];
        }
    };

    let (indices, formulas): (Vec<usize>, Vec<Formula>) = events
        .iter()
        .enumerate()
        .filter_map(|(index, event)| match event {
            Event::InlineMath(source) => Some((index, Formula { source, display: false })),
            Event::DisplayMath(source) => Some((index, Formula { source, display: true })),
            _ => None,
        })
        .unzip();
    if formulas.is_empty() {
        return Vec::new();
    }

    let mut mathml = Vec::with_capacity(formulas.len());
    let mut errors = Vec::new();
    for ((index, formula), result) in indices.into_iter().zip(&formulas).zip(render(&formulas)) {
        match result {
            Ok(rendered) => mathml.push((index, rendered)),
            Err(reason) => errors.push(Error::msg(format!(
                "Failed to render {language} math `{}`: {reason}",
                formula.source
            ))),
        }
    }

    for (index, rendered) in mathml {
        events[index] = Event::InlineHtml(rendered.into());
    }
    errors
}
