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
| `alt-text` | off | |
| `banana-in-box` | error | |
| `button-has-type` | off | `ignoreWithDirectives`, names only |
| `click-events-have-key-events` | off | `ignoreWithDirectives` (names only), `requireKeyCode`, `allowedKeyCodes` |
| `elements-content` | off | `allowList` |
| `eqeqeq` | error | `allowNullOrUndefined` |
| `interactive-supports-focus` | off | `allowList` |
| `label-has-associated-control` | off | `controlComponents`, `labelComponents`, `checkIds` |
| `mouse-events-have-key-events` | off | |
| `no-autofocus` | off | |
| `no-distracting-elements` | off | |
| `no-interpolation-in-attributes` | off | `allowSubstringInterpolation` |
| `no-negated-async` | error | |
| `prefer-at-else` | off | |
| `prefer-contextual-for-variables` | off | `allowedAliases` |
| `prefer-control-flow` | error | |
| `prefer-static-string-properties` | off | `ignore` |
| `require-switch-default` | off | |
| `role-has-required-aria` | off | |
| `table-scope` | off | |
| `valid-aria` | off | |

The accessibility rules are those of angular-eslint's `templateAccessibility` configuration. Their ARIA tables are generated from [`aria-query`](https://github.com/A11yance/aria-query) 5.3.2 and [`axobject-query`](https://github.com/A11yance/axobject-query) 4.1.0, the versions angular-eslint 22.9.0 uses, by `scripts/generate-aria-tables.mjs`. One difference: an element that `[ngStyle]="{ display: 'none' }"` or `{ visibility: 'hidden' }` hides is skipped, as angular-eslint means to but does not.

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

## What is missing

- 23 of the 44 rules angular-eslint has in version 22.9.0.
- Fixes and suggestions. angular-eslint has them for `banana-in-box`, `eqeqeq`, `no-negated-async` and the `prefer-` rules but `prefer-control-flow`, for `no-interpolation-in-attributes`, `no-autofocus`, `no-distracting-elements`, `role-has-required-aria`, `table-scope` and `valid-aria`.
- Editor integration.
- Regular expressions in `ignoreWithDirectives`.
- `overrides`, `extends` and `ignorePatterns` in the configuration.
- Directives in TypeScript comments: they do not apply to the inline template below them.
- Inline templates with an escape sequence or a `${}`. They are reported as `unchecked`, with a warning.
- Expressions Angular accepts but TypeScript does not, such as `{ \`a b\`: c }`. They are reported as `unchecked` too.
- What the Angular compiler checks beyond syntax, such as nested `i18n` markers. The build reports those.

Columns count UTF-8 bytes, as oxlint does and ESLint does not.

Some reports cover a different range than angular-eslint's, from the same start: a report on an element, such as a missing button type, marks the start tag instead of the whole element, and `prefer-control-flow` stops at the end of the expression.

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

The markup is parsed by [`oxc-htmlish-parser`](https://github.com/oxc-project/oxc-htmlish-parser), the parser of oxfmt, and the expressions by [`oxc_parser`](https://crates.io/crates/oxc_parser). Angular's pipes are taken out before TypeScript parses the rest, because it would read `a | b` as a bitwise or.

Files over 4 MiB, expressions over 16 KiB and brackets nested more than 256 levels deep are refused. Those limits bound the recursion of the parsers.

A rule is a type that implements `Rule`, listed in `crates/oxlint_angular_template_linter/src/rules/mod.rs`.

## License

Apache-2.0. The rules are modelled on angular-eslint, which is under the MIT license: see [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
