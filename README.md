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
| `attributes-order` | off | `alphabetical`, `order`, `customGroups` |
| `banana-in-box` | error | |
| `button-has-type` | off | `ignoreWithDirectives`, names only |
| `conditional-complexity` | off | `maxComplexity` |
| `cyclomatic-complexity` | off | `maxComplexity`, `variant` |
| `eqeqeq` | error | `allowNullOrUndefined` |
| `i18n` | off | `allowMarkupInContent`, `boundTextAllowedPattern`, `checkAttributes`, `checkDuplicateId`, `checkId`, `checkText`, `ignoreAttributes`, `ignoreTags`, `requireDescription`, `requireMeaning` |
| `no-any` | off | |
| `no-call-expression` | off | `allowList`, `allowPrefix`, `allowSuffix` |
| `no-duplicate-attributes` | off | `allowTwoWayDataBinding`, `allowStylePrecedenceDuplicates`, `ignore` |
| `no-empty-control-flow` | off | |
| `no-inline-styles` | off | `allowNgStyle`, `allowBindToStyle` |
| `no-interpolation-in-attributes` | off | `allowSubstringInterpolation` |
| `no-multi-token-class-key` | off | |
| `no-negated-async` | error | |
| `no-nested-tags` | off | |
| `no-non-null-assertion` | off | |
| `no-outerhtml` | off | |
| `no-positive-tabindex` | off | |
| `prefer-at-else` | off | |
| `prefer-at-empty` | off | |
| `prefer-built-in-pipes` | off | `disallowList`, `allowInOutputHandlers` |
| `prefer-class-binding` | off | |
| `prefer-contextual-for-variables` | off | `allowedAliases` |
| `prefer-control-flow` | error | |
| `prefer-let-for-async-pipe` | off | |
| `prefer-ngsrc` | off | |
| `prefer-self-closing-tags` | off | |
| `prefer-static-string-properties` | off | `ignore` |
| `prefer-style-binding` | off | `bindUnits` |
| `prefer-template-literal` | off | |
| `require-switch-default` | off | |
| `use-track-by-function` | off | `alias` |

`attributeNamePattern` in `customGroups`, and `boundTextAllowedPattern`, take the [syntax of the `regex` crate](https://docs.rs/regex/latest/regex/#syntax), which has no lookaround and no backreferences.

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

- The 11 accessibility rules, of the 44 rules angular-eslint has in version 22.9.0: `alt-text`, `click-events-have-key-events`, `elements-content`, `interactive-supports-focus`, `label-has-associated-control`, `mouse-events-have-key-events`, `no-autofocus`, `no-distracting-elements`, `role-has-required-aria`, `table-scope` and `valid-aria`.
- Fixes and suggestions. angular-eslint has them for `attributes-order`, `banana-in-box`, `eqeqeq`, `i18n`, `no-any`, `no-duplicate-attributes`, `no-interpolation-in-attributes`, `no-multi-token-class-key`, `no-negated-async`, `no-outerhtml`, `no-positive-tabindex`, and the `prefer-` rules but `prefer-built-in-pipes`, `prefer-class-binding`, `prefer-control-flow` and `prefer-let-for-async-pipe`.
- Editor integration.
- Regular expressions in `ignoreWithDirectives`.
- `overrides`, `extends` and `ignorePatterns` in the configuration.
- Directives in TypeScript comments: they do not apply to the inline template below them.
- Inline templates with an escape sequence or a `${}`. They are reported as `unchecked`, with a warning.
- Expressions Angular accepts but TypeScript does not, such as `{ \`a b\`: c }`. They are reported as `unchecked` too.
- What the Angular compiler checks beyond syntax, such as nested `i18n` markers. The build reports those.

Columns count UTF-8 bytes, as oxlint does and ESLint does not.

Some reports cover a different range than angular-eslint's, from the same start:

- `button-has-type`, `i18n`, `no-inline-styles` and `no-nested-tags` mark the start tag instead of the whole element.
- `cyclomatic-complexity` marks the head of the block.
- `no-empty-control-flow` and `prefer-at-empty` leave out the space after the name of the block.
- `prefer-control-flow` stops at the end of the expression.

`no-multi-token-class-key` marks the key even when the attribute has character references, where angular-eslint marks the whole value.

Four rules find a little less than angular-eslint's:

- `prefer-at-else` accepts `@if (a.length === 0) {} @if (b.length > 0) {}`, which tests two arrays, and two `@if` with `&nbsp;` between them.
- `no-interpolation-in-attributes` misses braces written as character references (`&#123;&#123; a }}`).
- `i18n` knows the character references of accented letters and ligatures (`&eacute;`, `&#233;`), not of other alphabets (`&alpha;`).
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
