//! Typst math to MathML, through the HTML export of the Typst compiler.

use std::sync::LazyLock;

use typst::comemo::Track;
use typst::diag::{FileError, FileResult, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::model::LateLinkResolver;
use typst::syntax::{FileId, Source};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Feature, Library, LibraryExt, World};
use typst_html::{HtmlDocument, HtmlElement, HtmlNode, HtmlOptions, tag};

use super::{Formula, Rendered};

/// The compiler memoizes what it computes. After each rendering, what was not used by the last
/// few is dropped: what all of them share stays, what only served one content goes.
const CACHE_MAX_AGE: usize = 10;

/// What the HTML encoder writes before the element it is given.
const DOCTYPE: &str = "<!DOCTYPE html>";

static LIBRARY: LazyLock<LazyHash<Library>> = LazyLock::new(|| {
    let features = [Feature::Html].into_iter().collect();
    LazyHash::new(Library::builder().with_features(features).build())
});

/// Converting math to MathML does not involve any layout, so there is no need for fonts.
static FONTS: LazyLock<LazyHash<FontBook>> = LazyLock::new(|| LazyHash::new(FontBook::new()));

/// The compiler's view of the outside: a single document, made of the formulas to render.
/// There is nothing else, so formulas can neither read files nor import packages.
struct MathWorld {
    document: Source,
}

impl World for MathWorld {
    fn library(&self) -> &LazyHash<Library> {
        &LIBRARY
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &FONTS
    }

    fn main(&self) -> FileId {
        self.document.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.document.id() {
            Ok(self.document.clone())
        } else {
            Err(FileError::AccessDenied)
        }
    }

    fn file(&self, _: FileId) -> FileResult<Bytes> {
        Err(FileError::AccessDenied)
    }

    fn font(&self, _: usize) -> Option<Font> {
        None
    }

    fn today(&self, _: Option<Duration>) -> Option<Datetime> {
        None
    }
}

pub(super) fn render(formulas: &[Formula]) -> Rendered {
    let rendered = match render_together(formulas) {
        Ok(mathml) => mathml.into_iter().map(Ok).collect(),
        // The compiler stops at the first error. Rendering the formulas one by one is slower
        // but tells which ones are broken, and the build is failing anyway.
        Err(reason) => {
            let one_by_one: Rendered = formulas
                .iter()
                .map(|formula| {
                    render_together(std::slice::from_ref(formula))
                        .map(|mut mathml| mathml.remove(0))
                })
                .collect();
            if one_by_one.iter().all(Result::is_ok) {
                log::warn!("Typst formulas were rendered one by one, together they fail: {reason}");
            }
            one_by_one
        }
    };
    typst::comemo::evict(CACHE_MAX_AGE);
    rendered
}

/// Renders all the formulas in a single compilation, which costs a lot less than one each.
fn render_together(formulas: &[Formula]) -> Result<Vec<String>, String> {
    let world = MathWorld { document: Source::detached(document(formulas)) };
    let html = typst::compile::<HtmlDocument>(&world)
        .output
        .map_err(|diagnostics| describe(&diagnostics))?;

    let mut equations = Vec::with_capacity(formulas.len());
    collect_equations(&html.root().children, &mut equations);
    if equations.len() != formulas.len() {
        return Err(format!(
            "expected {} equations from Typst but got {}",
            formulas.len(),
            equations.len()
        ));
    }

    let links = LateLinkResolver::new(None, html.introspector().as_ref());
    equations
        .into_iter()
        .map(|equation| {
            let encoded =
                typst_html::html_in_bundle(equation, &HtmlOptions::default(), links.track())
                    .map_err(|diagnostics| describe(&diagnostics))?;
            encoded
                .strip_prefix(DOCTYPE)
                .map(str::to_owned)
                .ok_or_else(|| format!("unexpected output of the Typst HTML encoder: {encoded}"))
        })
        .collect()
}

/// A Typst document made of one equation per formula, in order.
///
/// A formula is passed as a string to evaluate rather than written between dollar signs:
/// whatever it contains, it cannot end its equation early and spill over the following ones.
fn document(formulas: &[Formula]) -> String {
    let mut document = String::new();
    for formula in formulas {
        document.push_str("#math.equation(block: ");
        document.push_str(if formula.display { "true" } else { "false" });
        document.push_str(", eval(\"");
        for c in formula.source.chars() {
            match c {
                '\\' => document.push_str("\\\\"),
                '"' => document.push_str("\\\""),
                '\n' => document.push_str("\\n"),
                '\r' => document.push_str("\\r"),
                '\t' => document.push_str("\\t"),
                _ => document.push(c),
            }
        }
        document.push_str("\", mode: \"math\"))\n\n");
    }
    document
}

/// The `<math>` elements of the document, in order.
fn collect_equations<'a>(nodes: &'a [HtmlNode], equations: &mut Vec<&'a HtmlElement>) {
    for node in nodes {
        if let HtmlNode::Element(element) = node {
            if element.tag == tag::mathml::math {
                equations.push(element);
            } else {
                collect_equations(&element.children, equations);
            }
        }
    }
}

fn describe(diagnostics: &[SourceDiagnostic]) -> String {
    let mut description = String::new();
    for (i, diagnostic) in diagnostics.iter().enumerate() {
        if i > 0 {
            description.push_str("; ");
        }
        description.push_str(&diagnostic.message);
        for hint in &diagnostic.hints {
            description.push_str(&format!(" (hint: {})", hint.v));
        }
    }
    description
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formulas_cannot_escape_the_string_they_are_evaluated_from() {
        let formulas = [Formula { source: "a\" + \\\"b\n\tc", display: true }];
        assert_eq!(
            document(&formulas),
            "#math.equation(block: true, eval(\"a\\\" + \\\\\\\"b\\n\\tc\", mode: \"math\"))\n\n"
        );
    }
}
