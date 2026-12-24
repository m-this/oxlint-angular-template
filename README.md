# oxlint-angular-template

> This project is independent of [oxc](https://github.com/oxc-project/oxc), and it is not an oxlint plugin. For a plugin, see [`oxlint-plugin-angular-template`](https://github.com/MerlinMoos/oxlint-plugin-angular-template), which runs angular-eslint itself inside oxlint.

Lints Angular applications in Rust: the templates, in `.html` files and inline in components, and the [TypeScript code](#typescript) with the rules oxlint does not have. This is a prototype.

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

Warnings do not fail a run, except with the options of oxlint: `--deny-warnings` for any, `--max-warnings <N>` for more than `N`.

It skips hidden files, files ignored by git and `node_modules`.

## Editors

`oxlint-angular-template --lsp` is a language server on stdin and stdout, as `oxlint --lsp` is. It reports on the `.html` and `.ts` files open in the editor what the command line reports, with the same configuration: when a file opens, 150 ms after the last change, and when it is saved.

It uses the closest `oxlint-angular-template.json` above the file, within the folder open in the editor, as the command line does from that directory. `--config` gives one for all files instead. The default rules apply without any. A change of the configuration shows at once in an editor that watches files for the server, and otherwise the next time a file changes or is saved. This is also how a change of a file it `extends` shows.

Files over 4 MiB are not linted, nor are those opened after 128 others. A file shows 1,000 reports at most.

### Neovim

With 0.11 or later, in `init.lua`:

```lua
vim.lsp.config('oxlint_angular_template', {
  cmd = { 'oxlint-angular-template', '--lsp' },
  filetypes = { 'html', 'htmlangular', 'typescript' },
  root_markers = { 'oxlint-angular-template.json' },
  workspace_required = true,
})
vim.lsp.enable('oxlint_angular_template')
```

On Linux, Neovim does not watch files for servers by default.

### VS Code

VS Code only starts a language server from an extension, and this project has none yet. [Generic LSP Client (v2)](https://marketplace.visualstudio.com/items?itemName=zsol.vscode-glspc), which is not part of this project, starts any server. In `.vscode/settings.json`:

```json
{
  "glspc.server.command": "/path/to/oxlint-angular-template",
  "glspc.server.commandArguments": ["--lsp"],
  "glspc.server.languageId": ["html", "typescript"]
}
```

### Zed

Zed only starts a language server from an extension too, and there is none for this one yet. A [local extension](https://zed.dev/docs/extensions/languages#language-servers) can: list `HTML`, `Angular` and `TypeScript` as the `languages` of a server in its `extension.toml`, and return the path of this binary with `--lsp` from `language_server_command`. This has not been tried.

## Rules

### Templates

The 44 rules of angular-eslint 22.9.0 and three of ESLint 10.17.0 that work on any file, with the names, options and messages of [`@angular-eslint/eslint-plugin-template`](https://github.com/angular-eslint/angular-eslint/tree/main/packages/eslint-plugin-template).

| Rule | Default | Options |
| --- | --- | --- |
| `alt-text` | off | |
| `attributes-order` | off | `alphabetical`, `order`, `customGroups` |
| `banana-in-box` | error | |
| `button-has-type` | off | `ignoreWithDirectives` |
| `click-events-have-key-events` | off | `ignoreWithDirectives`, `requireKeyCode`, `allowedKeyCodes` |
| `conditional-complexity` | off | `maxComplexity` |
| `cyclomatic-complexity` | off | `maxComplexity`, `variant` |
| `elements-content` | off | `allowList` |
| `eqeqeq` | error | `allowNullOrUndefined` |
| `i18n` | off | `allowMarkupInContent`, `boundTextAllowedPattern`, `checkAttributes`, `checkDuplicateId`, `checkId`, `checkText`, `ignoreAttributes`, `ignoreTags`, `requireDescription`, `requireMeaning` |
| `interactive-supports-focus` | off | `allowList` |
| `label-has-associated-control` | off | `controlComponents`, `labelComponents`, `checkIds` |
| `max-len` | off | as in ESLint: a length, a tab width, then an object |
| `max-lines` | off | a number, or `max`, `skipBlankLines`, `skipComments` |
| `mouse-events-have-key-events` | off | |
| `no-any` | off | |
| `no-autofocus` | off | |
| `no-call-expression` | off | `allowList`, `allowPrefix`, `allowSuffix` |
| `no-distracting-elements` | off | |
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
| `no-restricted-syntax` | off | selectors, or objects with `selector` and `message` |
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
| `role-has-required-aria` | off | |
| `table-scope` | off | |
| `use-track-by-function` | off | `alias` |
| `valid-aria` | off | |

The accessibility rules are those of angular-eslint's `templateAccessibility` configuration. Their ARIA tables are generated from [`aria-query`](https://github.com/A11yance/aria-query) 5.3.2 and [`axobject-query`](https://github.com/A11yance/axobject-query) 4.1.0, the versions angular-eslint 22.9.0 uses, by `scripts/generate-aria-tables.mjs`. One difference: an element that `[ngStyle]="{ display: 'none' }"` or `{ visibility: 'hidden' }` hides is skipped, as angular-eslint means to but does not.

`attributeNamePattern` in `customGroups`, and `boundTextAllowedPattern`, take the [syntax of the `regex` crate](https://docs.rs/regex/latest/regex/#syntax), which has no lookaround and no backreferences.

[`max-len`](https://eslint.org/docs/latest/rules/max-len) and [`max-lines`](https://eslint.org/docs/latest/rules/max-lines) count what ESLint counts on a template. That makes two of their options different from what they say. angular-eslint tells ESLint of no string and no template literal, so `ignoreStrings`, `ignoreTemplateLiterals` and `ignoreRegExpLiterals` are read and change nothing. For the same reason `skipComments` skips every line a comment is on, even next to an element. ESLint 10.17.0 crashes when `max-len` has an option about comments and a template has one; here it works. An inline template has its own line count, from its opening quote.

[`no-restricted-syntax`](https://eslint.org/docs/latest/rules/no-restricted-syntax) takes the selectors that work with angular-eslint, on the same tree:

```json
{
  "rules": {
    "no-restricted-syntax": [
      "error",
      { "selector": "Element[name='marquee']", "message": "Use an animation." },
      "Element[name='table']:not(:has(> Element[name='caption']))",
      "BoundAttribute[name=/^aria-/] > * > LiteralPrimitive"
    ]
  }
}
```

It reads `*`, the kinds of node, `a > b`, `a b`, `a, b`, `:matches()`, `:is()`, `:not()`, `:has()`, and attributes: `[name]`, `[name='a']`, `[name!='a']`, `[name=/a/i]`. Anything else that ESLint takes, such as `a + b`, `:nth-child()` or `[name.length>1]`, is a configuration error; `eslint/no-restricted-syntax` takes it for [TypeScript](#typescript). So is a kind of node that no template has, which ESLint ignores. `:has(> a > b)` means what it does in CSS, where ESLint only finds an `a` with a `b` right inside it. These are the attributes that can be tested:

| Node | Attributes |
| --- | --- |
| `Element`, `BoundAttribute`, `LetDeclaration`, `PropertyRead`, `SafePropertyRead`, `BindingPipe` | `name` |
| `TextAttribute` | `name`, `value` |
| `BoundEvent` | `name`, `target` |
| `Template` | `tagName` |
| `Content` | `name`, `selector` |
| `Text`, `LiteralPrimitive` | `value` |
| `Binary` | `operation` |
| `Unary` | `operator` |
| `Object`, a key of a `LiteralMap` | `key` |

The other kinds are in `KINDS`, in `crates/oxlint_angular_template_linter/src/rules/syntax_tree.rs`. An attribute without a kind of node, as in `[value]`, is only looked for on the nodes of this table. The variables of the `@error` of a `@boundary` are not in the tree, and text under `ngNonBindable` is not split at its blocks.

### TypeScript

These run on the code of `.ts` files, `.d.ts` included. They are rules of [`@angular-eslint/eslint-plugin`](https://github.com/angular-eslint/angular-eslint/tree/main/packages/eslint-plugin) 22.9.0, ESLint 10.17.0 and typescript-eslint 8.77.0 that oxlint 1.99.0 does not have, with their names, options and messages. All are off by default.

| Rule | Options |
| --- | --- |
| `component-class-suffix` | `suffixes` |
| `component-selector` | `type`, `prefix`, `style`, or an array of two of these |
| `contextual-lifecycle` | |
| `directive-class-suffix` | `suffixes` |
| `directive-selector` | as `component-selector` |
| `eslint/max-len` | as in ESLint |
| `naming-convention` | as in typescript-eslint, without `types` and the `unused` modifier |
| `no-empty-lifecycle-method` | |
| `no-input-rename` | `allowedNames` |
| `no-inputs-metadata-property` | |
| `no-output-native` | |
| `no-output-on-prefix` | |
| `no-output-rename` | |
| `no-outputs-metadata-property` | |
| `eslint/no-restricted-syntax` | as in ESLint |
| `no-undef-init` | |
| `prefer-inject` | |
| `prefer-on-push-component-change-detection` | `allowExplicitOnPush` |
| `prefer-output-emitter-ref` | |
| `prefer-output-readonly` | |
| `prefer-signals` | as in angular-eslint, without `useTypeChecking` |
| `prefer-standalone` | `allowExplicitStandalone` |
| `spaced-comment` | as in ESLint |
| `use-lifecycle-interface` | |
| `use-pipe-transform-interface` | |

The rules read one file at a time, without its types. An option that needs them, or the scopes of the code, is a configuration error: `types` and `unused` in `naming-convention`, `useTypeChecking` in `prefer-signals`.

`eslint/no-restricted-syntax` reads all of [esquery](https://github.com/estools/esquery) but `!a`, on the tree typescript-eslint makes:

```json
{
  "rules": {
    "eslint/no-restricted-syntax": [
      "error",
      { "selector": "CallExpression[callee.property.name='bypassSecurityTrustHtml']", "message": "Sanitize it." },
      "TSAsExpression > TSAsExpression.expression > TSUnknownKeyword.typeAnnotation"
    ]
  }
}
```

A kind of node or an attribute that TypeScript code never has is a configuration error, which catches typing mistakes.

`max-len` and `no-restricted-syntax` are the names of two rules each. Without `eslint/`, they check templates only, as in 0.2.0. With it, they check the code of `.ts` files only. Each has its own severity and options, so an ESLint configuration that has one of them for both kinds of files needs it twice here. `eslint/max-len` measures every line of a file, those of inline templates too.

The tests run the test cases of the three projects and compare messages and positions with what ESLint reports. `scripts/generate-rule-cases.mjs` writes them.

### Configuration

`oxlint-angular-template.json` in the current directory, or the file given to `--config`, changes the rules. The prefixes are optional: `@angular-eslint/template/` for the rules of templates, `@angular-eslint/`, `@typescript-eslint/` and `eslint/` for the others. Only `eslint/max-len` and `eslint/no-restricted-syntax` need theirs.

```json
{
  "rules": {
    "@angular-eslint/template/button-has-type": "error",
    "@angular-eslint/template/eqeqeq": ["warn", { "allowNullOrUndefined": true }]
  }
}
```

`extends`, `overrides` and `ignorePatterns` work as in [oxlint's configuration](https://oxc.rs/docs/guide/usage/linter/config.html):

```json
{
  "extends": ["./config/angular-template.json"],
  "ignorePatterns": ["dist", "src/generated/**"],
  "overrides": [
    {
      "files": ["src/legacy/**"],
      "excludeFiles": ["src/legacy/new/**"],
      "rules": { "prefer-control-flow": "off" }
    }
  ]
}
```

- `extends` takes paths, relative to the file that has it. Extended files apply from the first to the last, then the file itself. A rule's severity and options are replaced together. Names such as `recommended` are refused.
- `overrides` apply in order, those of extended files first. A glob without a `/` matches in every directory. Globs are relative to the directory of the first configuration file.
- `ignorePatterns` follows the `.gitignore` syntax, from the same directory, also for files named on the command line. As in oxlint, extended files do not pass theirs on.
- Unlike oxlint, which only refuses cycles, a chain of more than 16 extensions or more than 64 extended files is refused too.

`options` takes `denyWarnings`, `maxWarnings` and `reportUnusedDisableDirectives`, as in oxlint, and [`externalRules`](#unused-comments). The command line goes first.

The configuration files of nested directories are not looked for, and `overrides` takes `files`, `excludeFiles` and `rules` only.

An entry of `ignoreWithDirectives` written as `/^tui/i` is a regular expression, with the flags of JavaScript. It runs on the [`regex`](https://docs.rs/regex) crate, so look-around and backreferences are refused, as is the `y` flag.

`eslint-disable`, `eslint-enable`, `eslint-disable-line` and `eslint-disable-next-line` work in HTML comments, with or without rule names. `oxlint-` works as a prefix too.

They also work in the `//` and `/* */` comments that Angular accepts between the attributes of a start tag, since 22.0:

```html
<button
  // eslint-disable-next-line eqeqeq -- the API sends numbers as strings
  [disabled]="count == 0"
  /* eslint-disable-next-line no-call-expression */
  [title]="label()"
></button>
```

They cover what they do in HTML comments: `eslint-disable-next-line` the line after the comment, not the whole attribute, and `eslint-disable` everything up to an `eslint-enable`, past the end of the tag. A report on the element itself, such as that of `button-has-type`, is where its tag starts. To disable it, put `eslint-disable-line` on the line of the `<`, or an HTML comment before the tag. As in HTML comments, `eslint-disable` and `eslint-enable` work after `//` too, where ESLint only takes them in `/* */`.

They work in the TypeScript comments of a component as well, for its inline template. `eslint-disable-next-line` above the `template` property, or above the `const` it names, covers the whole template. The rules need their prefix there, `@angular-eslint/template/` or `angular-template/`: `eqeqeq` alone is the rule for TypeScript code.

The rules for TypeScript code go by the names ESLint has for them, such as `max-len`, `@angular-eslint/prefer-inject` or `@typescript-eslint/naming-convention`. When both `max-len` rules are on, `max-len` in such a comment covers both.

`/* eslint max-len: "off" */`, or `0`, turns a rule off in the whole file, in TypeScript and in templates, but not in a `//` comment. Other severities and options in such a comment are not read: set them in the configuration.

#### Unused comments

`--report-unused-disable-directives` warns about the comments that disable nothing, as `unused-disable-directive`. `--report-unused-disable-directives-severity` takes `off`, `warn` or `error` instead. A name that is not of a rule here counts as unused in a template. A template with a `syntax` or `unchecked` report is left out, since a comment may be there for what was not checked.

In TypeScript comments, a rule that does not run here may be one of oxlint or ESLint, and nothing tells whether it had something to report. Such a name is left alone, and so is a comment without names. `externalRules` tells which rules the other tools run, as names or globs, and the rest is then reported:

```json
{
  "options": {
    "reportUnusedDisableDirectives": "warn",
    "externalRules": ["no-console", "@typescript-eslint/*"]
  }
}
```

- A name that is in the list is never reported.
- A name that is not in it, and is not of a rule that runs here, is unused: no tool has a use for it.
- A comment without names is reported when it disables nothing here and the list is empty, `[]`. With other tools, it may be for one of their rules.

Names are compared as the comments have them, plugin included. `*` does not go past a `/`. The list of a file replaces those of the files it extends.

### Syntax

A template that cannot be parsed is reported as `syntax`. So is what the Angular compiler refuses in a template it can parse, with its messages, as far as the template alone tells:

- expressions it does not read: `{{ }}`, `{{ a. }}`, `{{ a b }}`, `{{ a | }}`, `new Date()`, an assignment in a binding, a pipe in an event;
- an `i18n` element inside another one;
- two `*` directives on an element, `let-` outside of `ng-template`, `attr.` bindings on `ng-container`, and references that are named twice or badly;
- events without a statement, and two-way bindings to something that cannot be assigned;
- `@if`, `@for` and `@switch` with missing, unknown or repeated parts, such as a `@for` without `track`;
- blocks that do not follow the one they go with, repeated blocks of a `@defer`, unknown blocks, and `@let` without a value.

angular-eslint stops at the first of these errors. Here the rules still run, and every error is reported.

An expression Angular accepts and the parser of this project does not, such as `1.5.2`, is no error: no rule checks it, and a warning, `unchecked`, says so.

### Inline templates

A `template` can be a string, a template literal or a sum of them, with escape sequences. A `${}` is replaced by its value when it holds a literal, or a `const` of the same file that is a string, a whole number or a template literal of those. Reports stay at their place in the file; one inside an inserted value covers the whole `${}`.

The other values are not known, imported constants included. A warning, `unchecked`, marks the first one of a template, and what may depend on them is left out:

- the start tags and the expressions that contain one are not checked;
- the rules that look further than one tag or expression, such as `alt-text`, `i18n`, `no-call-expression`, `prefer-at-else` or `prefer-self-closing-tags`, do not run on that template;
- a syntax error is not reported.

This assumes that a value is whole: one that opens a comment or a quote closed by another `${}` is misread.

## Fixes

`--fix` writes the fixes that keep the meaning of the code, `--fix-suggestions` the changes that may not. Both report what is left. The split is angular-eslint's:

| Rule | `--fix` | `--fix-suggestions` |
| --- | --- | --- |
| `banana-in-box` | yes | |
| `eqeqeq` | against a string that is not a number | otherwise |
| `no-interpolation-in-attributes` | a value that is one interpolation | |
| `no-negated-async` | | `!a \| async` only |
| `prefer-at-else` | yes | |
| `prefer-contextual-for-variables` | yes | |
| `prefer-static-string-properties` | yes | |
| `no-undef-init` | yes, except next to a comment | |
| `prefer-output-readonly` | | yes |
| `prefer-signals` | the missing `readonly` | |
| `spaced-comment` | yes | |
| `no-input-rename`, `no-output-rename` | an alias that is the name of the property | |
| `use-lifecycle-interface`, `use-pipe-transform-interface` | the interface and its import | |

What a comment disables is not fixed either.

`!(a | async)` has three suggestions, comparing with `false`, `null` or `undefined`: none of them is picked.

As in ESLint, fixes that overlap or touch are not made together: the file is linted again, at most 10 times. A pass that would leave something unreadable is dropped.

No fix is made, unlike in angular-eslint, when it would:

- end the string literal of an inline template, with its quote, a `\`, a `${` or a new line;
- replace an escape sequence, a `${}` or the join of two literals in an inline template;
- change an inline template with a value that is not known, since nothing tells whether it can still be read;
- drop what surrounds the brackets in `(a[b])`;
- turn a `{{` in a string literal into an interpolation;
- use a `@for` variable where it does not exist: in `@empty`, or other than `$index` in `track`;
- replace an alias that the loop declares again, with `@let` or `#name`, say;
- add an interface that the class could not implement: its method is missing, not public, static, optional, or has other parameters than those of the interface;
- add an interface to a class without a name, or one that extends `A<B>` or `(A)`;
- import an interface when the file has something else with its name, or imports it under another one;
- leave a comma alone, as in `@Input('a',) a`, or an `input<string>(undefined)` whose type needs its options.

## What is missing

- The options of rules for TypeScript that need types or scopes, listed [above](#typescript).
- The fixes and suggestions angular-eslint has for `attributes-order`, `i18n`, `no-any`, `no-autofocus`, `no-distracting-elements`, `no-duplicate-attributes`, `no-multi-token-class-key`, `no-outerhtml`, `no-positive-tabindex`, `prefer-at-empty`, `prefer-ngsrc`, `prefer-self-closing-tags`, `prefer-style-binding`, `prefer-template-literal`, `role-has-required-aria`, `table-scope` and `valid-aria`.
- The suggestions of angular-eslint for `no-empty-lifecycle-method`, `no-input-rename` and `no-output-rename`, and what it changes for `prefer-on-push-component-change-detection` and `prefer-standalone`.
- Fixes and suggestions in editors: the [language server](#editors) only reports.
- Extensions for VS Code and Zed.
- Configuration files in nested directories.
- What the Angular compiler refuses in `@content` and `@boundary` blocks, in the triggers and timings of `@defer`, and in the attributes `i18n-` cannot translate. The build reports those, and all that takes types.

Columns count UTF-8 bytes, as oxlint does and ESLint does not.

Some reports cover a different range than angular-eslint's, from the same start:

- a report on an element, such as those of `button-has-type`, `alt-text`, `i18n`, `no-inline-styles` and `no-nested-tags`, marks the start tag instead of the whole element.
- `cyclomatic-complexity` marks the head of the block.
- `no-empty-control-flow` and `prefer-at-empty` leave out the space after the name of the block.
- `prefer-control-flow` stops at the end of the expression.

`no-multi-token-class-key` marks the key even when the attribute has character references, where angular-eslint marks the whole value.

As in angular-eslint, no rule looks into an ICU message (`{n, plural, =0 {…}}`), neither at its elements nor at its expressions. What Angular refuses there is still reported as `syntax`.

Four rules find a little less than angular-eslint's:

- `prefer-at-else` accepts `@if (a.length === 0) {} @if (b.length > 0) {}`, which tests two arrays, and two `@if` with `&nbsp;` between them.
- `no-interpolation-in-attributes` misses braces written as character references (`&#123;&#123; a }}`).
- `i18n` knows the character references of accented letters and ligatures (`&eacute;`, `&#233;`), not of other alphabets (`&alpha;`).
- `prefer-contextual-for-variables` does not take `1 - $count` for `$count - 1`.

## Speed

### Templates

On 1,792 small templates (145 kB in total), with the same five rules, three runs each:

| | Time |
| --- | --- |
| ESLint 10.17.0 with angular-eslint 22.9.0 | 1.48 to 1.86 s |
| This binary, 10 threads | 11 to 16 ms |
| This binary, 1 thread | 19 to 20 ms |

The rules are `banana-in-box`, `button-has-type`, `eqeqeq`, `no-negated-async` and `prefer-control-flow`. Times are for the whole process, so ESLint's include the start of Node.js 26.15.0 and the loading of its plugins, which weigh a lot on files this small. Measured on an Intel Core i7-1355U under WSL 2, with a release build by Rust 1.100.1.

### TypeScript code

On the 2,362 `.ts` files of [angular/components](https://github.com/angular/components) (329,000 lines), with all the rules for TypeScript on, five runs on a machine with other work:

| | Time |
| --- | --- |
| ESLint 10.17.0, one run | 25.4 s |
| This binary, 10 threads | 0.9 to 1.3 s |
| This binary, 1 thread | 2.9 to 5.1 s |

ESLint's time leaves out its start. This binary's includes the 698 `.html` files.

## How it works

| Crate | Role |
| --- | --- |
| `oxlint_angular_template_syntax` | Parses templates and finds them in components |
| `oxlint_angular_template_linter` | Runs the rules, reads the configuration and the `eslint-disable` comments |
| `oxlint_angular_template` | The command line and the language server |

The markup is parsed by [`oxc-htmlish-parser`](https://github.com/oxc-project/oxc-htmlish-parser), the parser of oxfmt, and the expressions by [`oxc_parser`](https://crates.io/crates/oxc_parser). Angular's pipes are taken out before TypeScript parses the rest, because it would read `a | b` as a bitwise or. What Angular accepts and TypeScript does not is rewritten first: template literals as keys (``{ `a b`: c }``), names reserved in TypeScript only (`delete(item)`), `??` next to `||` or `&&` without parentheses, and strings over several lines.

Another parser, for expressions only, follows the lexer and the parser of `@angular/compiler` 22.3.4 and stops at the first error. It is what tells an expression Angular refuses from one that is only unreadable here.

Files over 4 MiB, expressions over 16 KiB and brackets nested more than 256 levels deep are refused. Those limits bound the recursion of the parsers.

The rules for TypeScript code run on the ESTree that `oxc_parser` writes for typescript-eslint. It is read once per file, and only when a rule asks for it.

A rule is a type that implements `Rule`, listed in `crates/oxlint_angular_template_linter/src/rules/mod.rs` or, for TypeScript code only, in `rules/typescript.rs`. One that looks at nothing but a start tag or an expression says so with `is_local`, and then runs on inline templates with unknown values too.

## License

Apache-2.0. The rules are modelled on angular-eslint, ESLint and typescript-eslint, and tested with their test cases. They are under the MIT license: see [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
