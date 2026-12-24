use std::fmt::Write as _;

use super::*;

const KINDS: [ExpressionKind; 5] = [
    ExpressionKind::Interpolation,
    ExpressionKind::Binding,
    ExpressionKind::Block,
    ExpressionKind::Action,
    ExpressionKind::TemplateBindings,
];

/// The compiler's version 22.3.4 accepts them.
#[test]
fn accepts_what_the_compiler_does() {
    let everywhere = [
        "a",
        "a.if?.b[c]?.[d]?.(e)",
        "a ? b ? c : d : e",
        "a ?? b || c && d",
        "a!.b!()",
        "(-a) ** b",
        "a ** b ** c",
        "typeof a === 'b'",
        "void 0",
        "a in b",
        "a instanceof b",
        "x => x",
        "(x, y) => x = y",
        "() => ({ a: 1 })",
        "{ a, 'b': 1, ...c, if: 2, }",
        "{}",
        "[1, ...a, ]",
        "f(...a, b)",
        "/[/]/g.test(a)",
        "a / b / c",
        "`a${{ b: 1 }.b}c`",
        "a`b${c}`",
        "1_000.5e-3",
        ".5",
        "1.5.2",
        "class",
        "delete",
        r"'\n\''",
        r"'\u00e9'",
        "'é'",
        "a\u{a0}+ b",
        "a[b] = c",
    ];
    for text in everywhere {
        for kind in KINDS {
            assert_eq!(check(text, kind), Ok(()), "{text} {kind:?}");
        }
    }
    let cases = [
        ("a | b:1:c | d", ExpressionKind::Interpolation),
        ("a ? b : c | d", ExpressionKind::Interpolation),
        ("(a | b).c", ExpressionKind::Interpolation),
        ("a // }", ExpressionKind::Interpolation),
        ("don't", ExpressionKind::Interpolation),
        ("'l'eau'", ExpressionKind::Interpolation),
        ("", ExpressionKind::Binding),
        ("// a", ExpressionKind::Binding),
        ("a = b; c.d += 1; e++; --f[g];", ExpressionKind::Action),
        ("(a)! ++", ExpressionKind::Action),
        ("a b", ExpressionKind::TemplateBindings),
        ("let a of b | async; index as i; trackBy: f", ExpressionKind::TemplateBindings),
        ("a as b, else c", ExpressionKind::TemplateBindings),
        ("let a = b-c", ExpressionKind::TemplateBindings),
    ];
    for (text, kind) in cases {
        assert_eq!(check(text, kind), Ok(()), "{text} {kind:?}");
    }
}

/// The compiler's version 22.3.4 refuses them, with the same messages.
#[test]
fn refuses_what_the_compiler_does() {
    use ExpressionKind::{Action, Binding, Interpolation, TemplateBindings};
    let mut reports = String::new();
    for (kind, text) in [
        (Interpolation, " "),
        (Interpolation, "// a"),
        (Binding, "{{ a }}"),
        (Binding, "a."),
        (Binding, "a |"),
        (Binding, "a.'b'"),
        (Binding, "a b"),
        (Binding, "new Date()"),
        (Binding, "a +"),
        (Binding, "a + )"),
        (Binding, "a; b"),
        (Binding, "a = b"),
        (Binding, "a++"),
        (Binding, "a ? b"),
        (Binding, "(a"),
        (Binding, "[a"),
        (Binding, "f(a b)"),
        (Binding, "{ a b }"),
        (Binding, "{ 1: a }"),
        (Binding, "a.#b"),
        (Binding, "#b"),
        (Binding, "é"),
        (Binding, "a..b"),
        (Binding, "'a"),
        (Binding, r"'\uzz'"),
        (Binding, "`a${b"),
        (Binding, "`a${}`"),
        (Binding, "/a"),
        (Binding, "/a/gg"),
        (Binding, "/a/x"),
        (Binding, "1__0"),
        (Binding, "1e"),
        (Binding, "() => { a }"),
        (Binding, "(x,) => x"),
        (Binding, "-a ** b"),
        (Action, "a | b"),
        (Action, "a?.b = c"),
        (Action, "a() ++"),
        (TemplateBindings, "(a"),
        (TemplateBindings, "let"),
        (TemplateBindings, "let a of b |"),
    ] {
        let error = check(text, kind).unwrap_err();
        let at = error.range.map_or("the end", |range| text.get(range).unwrap());
        writeln!(reports, "{text}\n  {} at `{at}`", error.message).unwrap();
    }
    insta::assert_snapshot!(reports);
}

#[test]
fn reports_at_the_place_in_the_source() {
    let source = "x=\"&quot;a&quot;  b \"";
    let span = Span::new(3, offset(source.len()) - 1);
    let error = check_expression(source, span, ExpressionKind::Binding).unwrap_err();
    assert_eq!(error.span.slice(source), "b");
    let error = check_expression("  a.  ", Span::new(0, 6), ExpressionKind::Block).unwrap_err();
    assert_eq!(error.span, Span::new(2, 4));
}

#[test]
fn says_nothing_about_references_it_does_not_decode() {
    let refused = |source: &str, kind| {
        check_expression(source, Span::new(0, offset(source.len())), kind).is_err()
    };
    assert!(!refused("a &eacute; b", ExpressionKind::Binding));
    assert!(refused("a &eacute; b", ExpressionKind::Block));
    assert!(refused("a &lt;", ExpressionKind::Binding));
}

#[test]
fn worst_case_code_fits_in_the_documented_stack() {
    let bytes = EXPRESSION_BYTES_MAX;
    let nested = crate::limits::NESTING_DEPTH_MAX;
    let check_all = move || {
        for text in [
            format!("{}a", "!".repeat(bytes - 1)),
            format!("a{}", "=a".repeat(bytes / 2 - 1)),
            format!("a{}", "?a:a".repeat(bytes / 4 - 1)),
            format!("{}a", "a=>".repeat(bytes / 3 - 1)),
            format!("{}a{}", "(".repeat(nested), ")".repeat(nested)),
        ] {
            assert_eq!(check(&text, ExpressionKind::Action), Ok(()));
        }
    };
    let thread = std::thread::Builder::new().stack_size(crate::limits::STACK_BYTES_MIN);
    thread.spawn(check_all).unwrap().join().unwrap();
}
