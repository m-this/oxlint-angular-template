//! Compared with ESLint 10.17.0 on angular-eslint's parser.

use super::super::tests::{assert_valid, invalid, only, refused};

const RULE: &str = "max-lines";

#[test]
fn counts_lines() {
    let lines = |count| "<br>\n".repeat(count);
    assert_valid(&only(RULE, ""), &["", &lines(300)]);
    assert_valid(&only(RULE, ", 2"), &["a\nb", "a\r\nb\r\n"]);
    insta::assert_snapshot!(invalid(
        &only(RULE, r#", { "max": 2 }"#),
        &["a\nb\n\n", "a\r\nb\r\nc\r\nd"]
    ));
}

#[test]
fn skips_blank_lines_and_comments() {
    let blank = only(RULE, r#", { "max": 1, "skipBlankLines": true }"#);
    assert_valid(&blank, &["\n \n\ta\n\n"]);
    insta::assert_snapshot!(invalid(&blank, &["\n \na\n\nb"]));
    let comments = only(RULE, r#", { "max": 1, "skipComments": true }"#);
    assert_valid(&comments, &["<!-- a\n\n b -->\nc", "a\n<b></b> <!-- c -->"]);
    insta::assert_snapshot!(invalid(&comments, &["<!-- a\n\n b -->\nc\n<!-- d -->\ne"]));
}

#[test]
fn refuses_other_options() {
    insta::assert_snapshot!(refused(
        RULE,
        &[r#""100""#, "1.5", "100, 2", r#"{ "max": -1 }"#, r#"{ "code": 80 }"#],
    ));
}
