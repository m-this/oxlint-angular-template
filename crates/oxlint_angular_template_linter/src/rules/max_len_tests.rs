//! Compared with ESLint 10.17.0 on angular-eslint's parser.

use super::super::tests::{assert_valid, invalid, only, refused};

const RULE: &str = "max-len";

#[test]
fn counts_characters_and_tab_stops() {
    assert_valid(&only(RULE, ""), &["", &"a".repeat(80)]);
    assert_valid(&only(RULE, ", 4"), &["é😀é😀", "\t", "abcd\r\nabcd\n"]);
    assert_valid(&only(RULE, ", 6, 2"), &["\t\tab", "a\t\tab"]);
    insta::assert_snapshot!(invalid(&only(RULE, ", 4"), &["abcd\r\nabcde\n\t<b></b>", "a\t😀\t"]));
    insta::assert_snapshot!(invalid(&only(RULE, r#", { "code": 3, "tabWidth": 0 }"#), &["\tabcd"]));
}

#[test]
fn ignores_urls_and_patterns() {
    let urls = only(RULE, r#", 10, { "ignoreUrls": true }"#);
    assert_valid(&urls, &[r#"<a href="https://example.org/a">a</a>"#]);
    insta::assert_snapshot!(invalid(&urls, &[r#"<a href="/example.org/a">a</a>"#]));
    let pattern = only(RULE, r#", { "code": 10, "ignorePattern": "^\\s*<svg" }"#);
    assert_valid(&pattern, &["  <svg></svg>"]);
    insta::assert_snapshot!(invalid(&pattern, &["<p><svg></svg></p>"]));
}

#[test]
fn measures_comments_apart() {
    let sources = [
        "<!-- 1234567890 -->",
        "<p></p> <!-- 1 --> <!-- 234567890 -->",
        "<p>123456</p> <!-- 1 -->",
        "<!-- 1\n 2345678901234\n --> <p>1234567</p>",
    ];
    let ignored = only(RULE, r#", 10, { "ignoreComments": true }"#);
    assert_valid(&ignored, &sources[..2]);
    insta::assert_snapshot!(invalid(&ignored, &sources[2..]));
    let trailing = only(RULE, r#", 10, { "ignoreTrailingComments": true }"#);
    assert_valid(&trailing, &sources[1..2]);
    insta::assert_snapshot!(invalid(&trailing, &[sources[0], sources[2], sources[3]]));
    insta::assert_snapshot!(invalid(
        &only(RULE, r#", 30, { "comments": 10 }"#),
        &[sources[0], sources[3]]
    ));
}

#[test]
fn refuses_other_options() {
    insta::assert_snapshot!(refused(
        RULE,
        &[
            r#""80""#,
            "-1",
            "80, 2, 3",
            r#"{ "code": "80" }"#,
            r#"{ "max": 80 }"#,
            r#"{ "ignorePattern": "(" }"#,
            r#"{ "ignoreStrings": 1 }"#,
        ],
    ));
}
