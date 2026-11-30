use config::{Config, MathEngine};
use errors::Result;
use markdown::Rendered;

mod common;

fn render(content: &str, engine: MathEngine) -> Result<Rendered> {
    let mut config = Config::default_for_test();
    config.markdown.math.engine = engine;
    common::render_with_config(content, config)
}

fn body(content: &str, engine: MathEngine) -> String {
    render(content, engine).unwrap().body
}

#[test]
fn dollars_are_plain_text_when_math_is_disabled() {
    let body = body("It costs $5, not $x$ or $$y$$.", MathEngine::None);
    assert_eq!(body, "<p>It costs $5, not $x$ or $$y$$.</p>\n");
}

#[test]
fn escaped_dollars_are_plain_text() {
    let body = body(r"It costs \$5 and \$10.", MathEngine::Latex);
    assert_eq!(body, "<p>It costs $5 and $10.</p>\n");
}

#[test]
fn math_in_code_is_left_alone() {
    let body = body("`$x$`\n\n```\n$$y$$\n```", MathEngine::Latex);
    assert!(!body.contains("<math"), "{body}");
    assert!(body.contains("$x$") && body.contains("$$y$$"), "{body}");
}

#[test]
fn latex_renders_inline_math() {
    let body = body(r"Euler: $e^{i\pi} + 1 = 0$.", MathEngine::Latex);
    assert!(!body.contains("display="), "{body}");
    insta::assert_snapshot!(body);
}

#[test]
fn latex_renders_display_math() {
    let body = body(r"$$\int_0^1 x^2 \, dx = \frac{1}{3}$$", MathEngine::Latex);
    assert!(body.contains(r#"<math display="block">"#), "{body}");
    insta::assert_snapshot!(body);
}

/// Without the math extension, Markdown eats the backslashes and reads `_` and `*` as emphasis.
#[test]
fn latex_is_not_mangled_by_markdown() {
    let cases = [
        r"$\{1,2,\dots,n\}$",
        r"$a_1 * b_2 * c_3$",
        r"$$\begin{matrix} 1 & 0 \\ 0 & 1 \end{matrix}$$",
    ];
    let body = body(&cases.join("\n\n"), MathEngine::Latex);
    assert!(!body.contains("<em>"), "{body}");
    insta::assert_snapshot!(body);
}

#[test]
fn latex_numbers_equations_and_resolves_references_across_the_page() {
    let content = r"
A reference to a later equation: $\eqref{second}$.

$$\begin{equation} a = b \end{equation}$$

$$\begin{equation} c = d \label{second} \end{equation}$$
";
    insta::assert_snapshot!(body(content, MathEngine::Latex));
}

#[test]
fn latex_error_names_the_formula() {
    let err = render(r"Fine: $x$. Broken: $\nosuchcommand{a}$.", MathEngine::Latex).unwrap_err();
    let message = err.to_string();
    assert!(message.contains(r"LaTeX math `\nosuchcommand{a}`"), "{message}");
    assert!(!message.contains("`x`"), "{message}");
}

#[test]
fn every_broken_formula_is_reported() {
    let err = render(r"$\nosuchcommand$ and $\neitherthisone$", MathEngine::Latex).unwrap_err();
    let message = err.to_string();
    assert!(
        message.contains(r"`\nosuchcommand`") && message.contains(r"`\neitherthisone`"),
        "{message}"
    );
}

#[test]
fn math_in_heading_is_rendered_and_readable_in_the_table_of_contents() {
    let rendered = render("# A bound of $O(n)$", MathEngine::Latex).unwrap();
    assert!(rendered.body.contains("<math"), "{}", rendered.body);
    assert_eq!(rendered.toc[0].title, "A bound of O(n)");
    assert_eq!(rendered.toc[0].id, "a-bound-of-o-n");
}

#[test]
fn math_is_rendered_in_summary() {
    let rendered = render("Intro with $x$.\n\n<!-- more -->\n\nRest.", MathEngine::Latex).unwrap();
    let summary = rendered.summary.unwrap();
    assert!(summary.contains("<math"), "{summary}");
}

#[test]
fn math_is_rendered_in_bottom_footnotes() {
    let mut config = Config::default_for_test();
    config.markdown.math.engine = MathEngine::Latex;
    config.markdown.bottom_footnotes = true;
    let body =
        common::render_with_config("Claim.[^1]\n\n[^1]: Since $x > 0$.", config).unwrap().body;
    let footnotes = body.split_once(r#"<section class="footnotes">"#).unwrap().1;
    assert!(footnotes.contains("<math"), "{body}");
}

/// A site set up for an engine that is missing must fail on its first page, math or not.
#[cfg(not(feature = "typst"))]
#[test]
fn typst_engine_needs_the_typst_feature() {
    for content in ["$x$", "No math here."] {
        let err = render(content, MathEngine::Typst).unwrap_err();
        assert!(err.to_string().contains("`typst` feature"), "{err}");
    }
}

#[cfg(feature = "typst")]
mod typst {
    use super::*;

    #[test]
    fn renders_inline_math() {
        let body = body("Pythagoras: $a^2 + b^2 = c^2$.", MathEngine::Typst);
        assert!(!body.contains("display="), "{body}");
        insta::assert_snapshot!(body);
    }

    #[test]
    fn content_without_math_is_left_alone() {
        assert_eq!(body("No math here.", MathEngine::Typst), "<p>No math here.</p>\n");
    }

    #[test]
    fn renders_display_math() {
        let body = body("$$sum_(k=1)^n k = (n(n+1))/2$$", MathEngine::Typst);
        assert!(body.contains(r#"<math display="block">"#), "{body}");
        insta::assert_snapshot!(body);
    }

    #[test]
    fn display_math_can_span_lines_and_end_with_a_comment() {
        let content = "$$\na &= b \\\n  &= c // trailing comment\n$$";
        let body = body(content, MathEngine::Typst);
        assert!(body.contains(r#"<math display="block">"#), "{body}");
        assert!(!body.contains("trailing comment"), "{body}");
    }

    /// All the formulas of a page are compiled together: each must come back in its own place.
    #[test]
    fn keeps_every_formula_in_its_place() {
        let content =
            "First $alpha$, then $beta$, then $alpha$ again.\n\n$$gamma$$\n\nLast $delta$.";
        insta::assert_snapshot!(body(content, MathEngine::Typst));
    }

    #[test]
    fn error_names_the_formula() {
        let err = render("Fine: $x$. Broken: $foo(1)$.", MathEngine::Typst).unwrap_err();
        let message = err.to_string();
        assert!(message.contains("Typst math `foo(1)`"), "{message}");
        assert!(message.contains("unknown variable: foo"), "{message}");
        assert!(!message.contains("`x`"), "{message}");
    }

    #[test]
    fn every_broken_formula_is_reported() {
        let err = render("$foo(1)$ and $qux(2)$", MathEngine::Typst).unwrap_err();
        let message = err.to_string();
        assert!(message.contains("`foo(1)`") && message.contains("`qux(2)`"), "{message}");
    }

    /// A formula that never closes its string must not swallow the ones after it.
    #[test]
    fn broken_formula_does_not_affect_the_following_ones() {
        let err = render(r#"$"unclosed$ then $y$"#, MathEngine::Typst).unwrap_err();
        let message = err.to_string();
        assert!(message.contains(r#"Typst math `"unclosed`"#), "{message}");
        assert!(!message.contains("`y`"), "{message}");
    }

    /// Content must not be able to read files of the machine building the site.
    #[test]
    fn cannot_read_files() {
        let err = render(r#"$#read("/etc/hosts")$"#, MathEngine::Typst).unwrap_err();
        assert!(err.to_string().contains(r#"Typst math `#read("/etc/hosts")`"#), "{err}");
    }

    #[test]
    fn cannot_import_packages() {
        assert!(render(r#"$#import "@preview/cetz:0.3.4"; x$"#, MathEngine::Typst).is_err());
    }
}
