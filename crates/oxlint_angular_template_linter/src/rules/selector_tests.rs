use super::{Language, Selector};

fn refusal(selector: &str, language: Language) -> String {
    Selector::parse(selector, language).unwrap_err()
}

#[test]
fn refuses_what_it_does_not_support() {
    let errors = [
        "",
        "Element >",
        "Element,",
        "Element + Text",
        "Element ~ Text",
        "Elment",
        "element",
        ":statement",
        ":first-child",
        "Element:nth-child(1)",
        "Element:not(Text",
        "Element:exit",
        "!Element > Text",
        "Element.children",
        "#Element",
        "Element[name.length=1]",
        "Element[value='a']",
        "[kind]",
        "[name>1]",
        "[name=type(string)]",
        "[name='a]",
        "[name=/a]",
        "[name=/(/]",
        "[name=/a/y]",
        "[name",
        "Element]",
        "[name=]",
        "Element:has(+ Text)",
        "Element:not(> Text)",
    ]
    .map(|selector| format!("{selector}\n=> {}", refusal(selector, Language::Template)));
    insta::assert_snapshot!(errors.join("\n"));
    let nested = format!("{}Text{}", ":not(".repeat(20), ")".repeat(20));
    assert_eq!(refusal(&nested, Language::Template), "is nested more than 16 levels deep");
    assert_eq!(refusal(&"*".repeat(5000), Language::Template), "is longer than 4096 bytes");
}

#[test]
fn refuses_what_typescript_does_not_have() {
    let errors = [
        "",
        "CallExpresion",
        "Element",
        "CallExpression.nothing",
        "CallExpression[calee.name='a']",
        "CallExpression:exit",
        "CallExpression:nth-child(n)",
        ":method",
        "!CallExpression > Identifier",
        "[name=type(text)]",
        "[name>/a/]",
        "[params.length>]",
        "Identifier +",
    ]
    .map(|selector| {
        let parsed = Selector::parse(selector, Language::TypeScript);
        format!("{selector}\n=> {}", parsed.map_or_else(|error| error, |_| "accepted".to_owned()))
    });
    insta::assert_snapshot!(errors.join("\n"));
}
