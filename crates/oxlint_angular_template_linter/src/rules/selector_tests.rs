use super::Selector;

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
    .map(|selector| format!("{selector}\n=> {}", Selector::parse(selector).unwrap_err()));
    insta::assert_snapshot!(errors.join("\n"));
    let nested = format!("{}Text{}", ":not(".repeat(20), ")".repeat(20));
    assert_eq!(Selector::parse(&nested).unwrap_err(), "is nested more than 16 levels deep");
    assert_eq!(Selector::parse(&"*".repeat(5000)).unwrap_err(), "is longer than 4096 bytes");
}
