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
fn typst_dollars_are_plain_text_when_math_is_disabled() {
    let body = body("It costs $5, not $x$ or $$y$$.", MathEngine::None);
    assert_eq!(body, "<p>It costs $5, not $x$ or $$y$$.</p>\n");
}

#[test]
fn typst_escaped_dollars_are_plain_text() {
    let body = body(r"It costs \$5 and \$10.", MathEngine::Typst);
    assert_eq!(body, "<p>It costs $5 and $10.</p>\n");
}

#[test]
fn typst_math_in_code_is_left_alone() {
    let body = body("`$x$`\n\n```\n$$y$$\n```", MathEngine::Typst);
    assert!(!body.contains("<math"), "{body}");
    assert!(body.contains("$x$") && body.contains("$$y$$"), "{body}");
}

#[test]
fn typst_renders_inline_math() {
    let body = body("Pythagoras: $a^2 + b^2 = c^2$.", MathEngine::Typst);
    assert!(!body.contains("display="), "{body}");
    insta::assert_snapshot!(body);
}

#[test]
fn typst_renders_display_math() {
    let body = body("$$sum_(k=1)^n k = (n(n+1))/2$$", MathEngine::Typst);
    assert!(body.contains(r#"<math display="block">"#), "{body}");
    insta::assert_snapshot!(body);
}

#[test]
fn typst_display_math_can_span_lines_and_end_with_a_comment() {
    let content = "$$\na &= b \\\n  &= c // trailing comment\n$$";
    let body = body(content, MathEngine::Typst);
    assert!(body.contains(r#"<math display="block">"#), "{body}");
    assert!(!body.contains("trailing comment"), "{body}");
}

/// Without the math extension, Markdown reads `_` and `*` as emphasis.
#[test]
fn typst_is_not_mangled_by_markdown() {
    let body = body("$a_1 * b_2 * c_3$ and $x_*$", MathEngine::Typst);
    assert!(!body.contains("<em>"), "{body}");
}

#[test]
fn typst_keeps_every_formula_in_its_place() {
    let content = "First $alpha$, then $beta$, then $alpha$ again.\n\n$$gamma$$\n\nLast $delta$.";
    insta::assert_snapshot!(body(content, MathEngine::Typst));
}

#[test]
fn typst_error_names_the_formula() {
    let err = render("Fine: $x$. Broken: $foo(1)$.", MathEngine::Typst).unwrap_err();
    let message = err.to_string();
    assert!(message.contains("Typst math `foo(1)`"), "{message}");
    assert!(message.contains("unknown variable: foo"), "{message}");
    assert!(!message.contains("`x`"), "{message}");
}

#[test]
fn typst_reports_every_broken_formula() {
    let err = render("$foo(1)$ and $qux(2)$", MathEngine::Typst).unwrap_err();
    let message = err.to_string();
    assert!(message.contains("`foo(1)`") && message.contains("`qux(2)`"), "{message}");
}

/// A formula that never closes its string must not swallow the ones after it.
#[test]
fn typst_broken_formula_does_not_affect_the_following_ones() {
    let err = render(r#"$"unclosed$ then $y$"#, MathEngine::Typst).unwrap_err();
    let message = err.to_string();
    assert!(message.contains(r#"Typst math `"unclosed`"#), "{message}");
    assert!(!message.contains("`y`"), "{message}");
}

/// Content must not be able to read files of the machine building the site.
#[test]
fn typst_cannot_read_files() {
    for formula in [r#"$#read("/etc/hosts")$"#, r#"$#import "/etc/hosts": x$"#] {
        assert!(render(formula, MathEngine::Typst).is_err(), "{formula}");
    }
}

#[test]
fn typst_cannot_import_packages() {
    assert!(render(r#"$#import "@preview/cetz:0.3.4"; x$"#, MathEngine::Typst).is_err());
}

#[test]
fn typst_math_in_heading_is_rendered_and_readable_in_the_table_of_contents() {
    let rendered = render("# A bound of $O(n)$", MathEngine::Typst).unwrap();
    assert!(rendered.body.contains("<math"), "{}", rendered.body);
    assert_eq!(rendered.toc[0].title, "A bound of O(n)");
    assert_eq!(rendered.toc[0].id, "a-bound-of-o-n");
}

#[test]
fn typst_math_is_rendered_in_summary() {
    let rendered = render("Intro with $x$.\n\n<!-- more -->\n\nRest.", MathEngine::Typst).unwrap();
    let summary = rendered.summary.unwrap();
    assert!(summary.contains("<math"), "{summary}");
}

#[test]
fn typst_math_is_rendered_in_bottom_footnotes() {
    let mut config = Config::default_for_test();
    config.markdown.math.engine = MathEngine::Typst;
    config.markdown.bottom_footnotes = true;
    let body =
        common::render_with_config("Claim.[^1]\n\n[^1]: Since $x > 0$.", config).unwrap().body;
    let footnotes = body.split_once(r#"<section class="footnotes">"#).unwrap().1;
    assert!(footnotes.contains("<math"), "{body}");
}
