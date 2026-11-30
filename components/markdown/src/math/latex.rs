use std::sync::LazyLock;

use math_core::{LatexToMathML, MathCoreConfig, MathDisplay};

use super::{Formula, Rendered};

static CONVERTER: LazyLock<LatexToMathML> = LazyLock::new(|| {
    LatexToMathML::new(MathCoreConfig::default(), Vec::new())
        .expect("there are no custom macros that could fail to parse")
});

pub(super) fn render(formulas: &[Formula]) -> Rendered {
    let snippets: Vec<(&str, MathDisplay)> = formulas
        .iter()
        .map(|formula| {
            let display = if formula.display { MathDisplay::Block } else { MathDisplay::Inline };
            (formula.source, display)
        })
        .collect();

    CONVERTER
        .convert_all(&snippets)
        .into_iter()
        .map(|result| result.map(|converted| converted.mathml).map_err(|err| err.to_string()))
        .collect()
}
