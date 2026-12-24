# oxlint-angular-template

> This project is independent of [oxc](https://github.com/oxc-project/oxc), and it is not an oxlint plugin. For a plugin, see [`oxlint-plugin-angular-template`](https://github.com/MerlinMoos/oxlint-plugin-angular-template), which runs angular-eslint itself inside oxlint.

Lints Angular templates in Rust: `.html` files, and the inline templates of components. This is a prototype.

oxlint does not lint templates. Its JavaScript plugins cannot bring a parser for another language, and it has no plugin interface for Rust. This is therefore a separate binary to run next to oxlint. It uses oxc's parsers and prints its reports in oxlint's formats.

## Try it

```sh
cargo run -p oxlint_angular_template -- examples
```

```text
  x angular-template(eqeqeq): Expected `===` but received `==`
   ,-[examples/counter.component.ts:6:18]
 5 |   template: `
 6 |     <p title="{{ count() == 1 ? 'one click' : 'clicks' }}">{{ count() }}</p>
   :                  ^^^^^^^^^^^^
```

`--format` takes `default`, `json` (the object `oxlint --format json` prints) or `unix`. The exit status is 0 without errors, 1 with errors, and 2 when the run failed.

It skips hidden files, files ignored by git, `node_modules` and `.d.ts` files.

## Rules

They keep the names, options and messages of [`@angular-eslint/eslint-plugin-template`](https://github.com/angular-eslint/angular-eslint/tree/main/packages/eslint-plugin-template).

| Rule | Default | Options |
| --- | --- | --- |
| `banana-in-box` | error | |
| `button-has-type` | off | `ignoreWithDirectives`, names only |
| `eqeqeq` | error | `allowNullOrUndefined` |
| `no-interpolation-in-attributes` | off | `allowSubstringInterpolation` |
| `no-negated-async` | error | |
| `prefer-at-else` | off | |
| `prefer-contextual-for-variables` | off | `allowedAliases` |
| `prefer-control-flow` | error | |
| `prefer-static-string-properties` | off | `ignore` |
| `require-switch-default` | off | |

`oxlint-angular-template.json` in the current directory, or the file given to `--config`, changes them. The `@angular-eslint/template/` prefix is optional.

```json
{
  "rules": {
    "@angular-eslint/template/button-has-type": "error",
    "@angular-eslint/template/eqeqeq": ["warn", { "allowNullOrUndefined": true }]
  }
}
```

`eslint-disable`, `eslint-enable`, `eslint-disable-line` and `eslint-disable-next-line` work in HTML comments, with or without rule names. `oxlint-` works as a prefix too.

They work in the TypeScript comments of a component as well, for its inline template. `eslint-disable-next-line` above the `template` property, or above the `const` it names, covers the whole template. The rules need their prefix there, `@angular-eslint/template/` or `angular-template/`: `eqeqeq` alone is the rule for TypeScript code.

### Syntax

A template that cannot be parsed is reported as `syntax`. So is what the Angular compiler refuses in a template it can parse, with its messages, as far as the template alone tells:

- an `i18n` element inside another one;
- two `*` directives on an element, `let-` outside of `ng-template`, `attr.` bindings on `ng-container`, and references that are named twice or badly;
- events without a statement, and two-way bindings to something that cannot be assigned;
- `@if`, `@for` and `@switch` with missing, unknown or repeated parts, such as a `@for` without `track`;
- blocks that do not follow the one they go with, repeated blocks of a `@defer`, unknown blocks, and `@let` without a value.

angular-eslint stops at the first of these errors. Here the rules still run, and every error is reported.

### Inline templates

A `template` can be a string, a template literal or a sum of them, with escape sequences. A `${}` is replaced by its value when it holds a literal, or a `const` of the same file that is a string, a whole number or a template literal of those. Reports stay at their place in the file; one inside an inserted value covers the whole `${}`.

The other values are not known, imported constants included. A warning, `unchecked`, marks the first one of a template, and what may depend on them is left out:

- the start tags and the expressions that contain one are not checked;
- `prefer-at-else`, `prefer-contextual-for-variables` and `require-switch-default`, which look further than one tag or expression, do not run on that template;
- a syntax error is not reported.

This assumes that a value is whole: one that opens a comment or a quote closed by another `${}` is misread.

## What is missing

- 34 of the 44 rules angular-eslint has in version 22.9.0, all the accessibility ones included.
- Fixes and suggestions. angular-eslint has them for `banana-in-box`, `eqeqeq`, `no-negated-async` and the `prefer-` rules but `prefer-control-flow`, and for `no-interpolation-in-attributes`.
- Editor integration.
- Regular expressions in `ignoreWithDirectives`.
- `overrides`, `extends` and `ignorePatterns` in the configuration.
- What the Angular compiler refuses in `@content` and `@boundary` blocks, in the triggers and timings of `@defer`, and in the attributes `i18n-` cannot translate, and the expressions it refuses but TypeScript accepts, such as `a = b` in a binding. The build reports those, and all that takes types.

Columns count UTF-8 bytes, as oxlint does and ESLint does not.

Some reports cover a different range than angular-eslint's, from the same start: a missing button type marks the start tag instead of the whole element, and `prefer-control-flow` stops at the end of the expression.

Three rules find a little less than angular-eslint's:

- `prefer-at-else` accepts `@if (a.length === 0) {} @if (b.length > 0) {}`, which tests two arrays, and two `@if` with `&nbsp;` between them.
- `no-interpolation-in-attributes` misses braces written as character references (`&#123;&#123; a }}`).
- `prefer-contextual-for-variables` does not take `1 - $count` for `$count - 1`.

## Speed

On 1,792 small templates (145 kB in total), with the same five rules, three runs each:

| | Time |
| --- | --- |
| ESLint 10.17.0 with angular-eslint 22.9.0 | 1.48 to 1.86 s |
| This binary, 10 threads | 11 to 16 ms |
| This binary, 1 thread | 19 to 20 ms |

The rules are `banana-in-box`, `button-has-type`, `eqeqeq`, `no-negated-async` and `prefer-control-flow`. Times are for the whole process, so ESLint's include the start of Node.js 26.15.0 and the loading of its plugins, which weigh a lot on files this small. Measured on an Intel Core i7-1355U under WSL 2, with a release build by Rust 1.100.1.

## How it works

| Crate | Role |
| --- | --- |
| `oxlint_angular_template_syntax` | Parses templates and finds them in components |
| `oxlint_angular_template_linter` | Runs the rules, reads the configuration and the `eslint-disable` comments |
| `oxlint_angular_template` | The command line |

The markup is parsed by [`oxc-htmlish-parser`](https://github.com/oxc-project/oxc-htmlish-parser), the parser of oxfmt, and the expressions by [`oxc_parser`](https://crates.io/crates/oxc_parser). Angular's pipes are taken out before TypeScript parses the rest, because it would read `a | b` as a bitwise or. What Angular accepts and TypeScript does not is rewritten first: template literals as keys (``{ `a b`: c }``), names reserved in TypeScript only (`delete(item)`), `??` next to `||` or `&&` without parentheses, and strings over several lines.

Files over 4 MiB, expressions over 16 KiB and brackets nested more than 256 levels deep are refused. Those limits bound the recursion of the parsers.

A rule is a type that implements `Rule`, listed in `crates/oxlint_angular_template_linter/src/rules/mod.rs`. One that looks at nothing but a start tag or an expression says so with `is_local`, and then runs on inline templates with unknown values too.

## License

Apache-2.0. The rules are modelled on angular-eslint, which is under the MIT license: see [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
