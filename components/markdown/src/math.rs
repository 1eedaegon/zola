//! Rendering of the math found in Markdown to MathML, when the site is built.
//!
//! Browsers display MathML natively, so pages need no script, stylesheet or font to show math.

use config::MathEngine;
use errors::Error;
use pulldown_cmark::Event;
use typml::MathDisplay;

/// Replaces every math event by the MathML it renders to.
///
/// Returns one error per formula that could not be rendered. Their events are left as they are.
pub(crate) fn render_events(events: &mut [Event], engine: MathEngine) -> Vec<Error> {
    match engine {
        // The parser was not looking for math: there is nothing to render
        MathEngine::None => Vec::new(),
        MathEngine::Typst => render_typst(events),
    }
}

/// Each formula is converted on its own by typml, which has Typst's parser and its conversion
/// of math to MathML without the rest of the compiler. A formula cannot read files.
fn render_typst(events: &mut [Event]) -> Vec<Error> {
    let mut errors = Vec::new();
    for event in events.iter_mut() {
        let (source, display) = match event {
            Event::InlineMath(source) => (source, MathDisplay::Inline),
            Event::DisplayMath(source) => (source, MathDisplay::Block),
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
