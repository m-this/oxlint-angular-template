//! The cases of angular-eslint 22.9.0.

use super::super::tests::{assert_valid, invalid, only};

const VALID_DEFAULT: &[&str] = &[
    "{{ foo }}",
    "{{ foo.bar }}",
    "{{ foo.bar.baz }}",
    "{{ foo?.bar }}",
    "{{ foo?.bar?.baz }}",
    "{{ user?.profile?.address?.city }}",
    "{{ foo ?? 'default' }}",
    "{{ (data?.items?.length ?? 0) > 0 }}",
    "{{ getValue() }}",
    "{{ foo?.getValue() }}",
    "{{ user?.getProfile()?.getName() }}",
    "{{ items[0] }}",
    "{{ items?.[0] }}",
    "{{ value | uppercase }}",
    "{{ user?.name | uppercase }}",
    "{{ value | pipe : arg }}",
    r#"<div [title]="user?.name"></div>"#,
    r#"<button (click)="handler(item)">Click</button>"#,
    "@if (condition) { <div>Content</div> }",
    "@if (user?.isActive) { <div>Active</div> }",
    "@for (item of items; track item.id) { <div>{{ item.name }}</div> }",
    "@for (item of data?.items; track item.id) { <div>{{ item.name }}</div> }",
    "@switch (status) { @case ('active') { <div>Active</div> } }",
    "@switch (user?.status) { @case ('active') { <div>Active</div> } }",
    "@let userId = 42;",
    "@let user = getUser();",
    r#"<div *ngIf="condition">Content</div>"#,
    "{{ a + b }}",
    "{{ value + 10 }}",
    "{{ a === b }}",
    "{{ value === 'test' }}",
    "{{ !value }}",
    "{{ a && b }}",
    "{{ condition ? value : other }}",
    "{{ condition ? 'yes' : 'no' }}",
];

#[test]
fn accepts_default() {
    assert_valid(&only("no-non-null-assertion", ""), VALID_DEFAULT);
}

const INVALID_DEFAULT: &[&str] = &[
    "{{ foo! }}",
    "{{ foo!.bar }}",
    "{{ user.name! | uppercase }}",
    "{{ user | uppercase : firstArg : secondArg! }}",
    "{{ user.name | uppercase : (prefix! | lowercase) }}",
    r#"<div [title]="user!.name"></div>"#,
    "@let user = a.b!.c;",
    "@let user = getUser()!;",
    "{{ x.y({ param: a.b!.c }) }}",
    "{{ getValue()! }}",
    "{{ foo.bar!.baz }}",
    "{{ foo?.bar!.baz }}",
    r#"<button (click)="handler(item!)">Click</button>"#,
    r#"<div *ngIf="foo!">Content</div>"#,
    "@if (user!) { <div>Content</div> }",
    "@if (user!.isActive) { <div>Active</div> }",
    "@for (item of items!; track item.id) { <div>{{ item.name }}</div> }",
    "@for (item of items; track item!.id) { <div>{{ item.name }}</div> }",
    "@switch (status!) { @case ('active') { <div>Active</div> } }",
    "@switch (status) { @case (activeStatus!) { <div>Active</div> } }",
    "{{ user.getProfile()!.getName() }}",
    "@if ((data!.items?.length ?? 0) > 0) { <div>Has items</div> }",
    "{{ user! ? user.name : 'Guest' }}",
    "{{ items![0] }}",
    "{{ items![0]?.[0] }}",
    "{{ items[0]! }}",
    "{{ value! + 10 }}",
    "{{ 10 + value! }}",
    "{{ value! === 'test' }}",
    "{{ !value! }}",
    "{{ condition! ? 'yes' : 'no' }}",
    "{{ condition ? value! : 'no' }}",
    "{{ a + b?.c! - d == 42 }}",
    "{{ a + b?.c! - d === 42 }}",
    "{{ a + b?.c! - d < 42 }}",
    "{{ a + b?.c! - d <= 42 }}",
    "{{ a + b?.c! - d > 42 }}",
    "{{ a + b?.c! - d >= 42 }}",
    "{{ condition ?? value! }}",
    "{{ condition ? 'yes' : value! }}",
    "{{ service!.getData() }}",
    "{{ x[y]![z] }}",
    "{{ x[y][z]! }}",
    "{{ x.y.z!() }}",
    "{{ x.y?.z!() }}",
];

#[test]
fn reports_default() {
    insta::assert_snapshot!(invalid(&only("no-non-null-assertion", ""), INVALID_DEFAULT));
}
