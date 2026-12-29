# Changelog

The releases before 0.3.0 are described on [GitHub](https://github.com/m-this/oxlint-angular-template/releases).

## 0.4.0

### Added

- Binaries for Linux on arm64, `aarch64-unknown-linux-gnu` and `aarch64-unknown-linux-musl`, which a container on an Apple Silicon Mac needs.
- Comments and trailing commas in the configuration, as in `.oxlintrc.json`.

### Changed

- Reports of `eslint/max-len` and `eslint/no-restricted-syntax` say `eslint(max-len)` and `eslint(no-restricted-syntax)`. Before, they said `angular-template(…)`, which is how the configuration names the rules for templates.
- The checksums of the macOS archives are in `SHA256SUMS-macos`. They come after the others, and `SHA256SUMS` no longer changes once it is published.

## 0.3.1

### Added

- `externalRules`, in `options`, names the rules that oxlint or ESLint run on the same files. With it, `--report-unused-disable-directives` reports the comments in TypeScript code for rules that no tool runs. With an empty list, it reports those without names too. Without it, nothing changes. The [README](README.md#unused-comments) has the details.
- `--fix` adds the interface that `use-pipe-transform-interface` and `use-lifecycle-interface` ask for, with its import, and removes an alias that repeats the name of its property for `no-input-rename` and `no-output-rename`. Where the fix of angular-eslint could leave code that does not compile, there is only the report.
- `/* eslint max-len: "off" */` turns a rule off in the whole file.

### Fixed

- `.d.ts` files are checked, as ESLint does. Before, they were skipped, even when named on the command line. To leave them out, add `*.d.ts` to `ignorePatterns`.

## 0.3.0

### Added

- 25 rules for the code of `.ts` files, from `@angular-eslint/eslint-plugin`, ESLint and typescript-eslint. All are off by default. The [README](README.md#typescript) lists them.
- `eslint/max-len` and `eslint/no-restricted-syntax` are two of them. `max-len` and `no-restricted-syntax`, without `eslint/`, still check templates only: a configuration made for 0.2.0 checks the same files with the same rules.
- Fixes for `no-undef-init`, `prefer-signals` and `spaced-comment`, and a suggestion for `prefer-output-readonly`.
- `eslint-disable` comments between the attributes of a start tag, in `//` and `/* */`, which Angular accepts since 22.0.

### Changed

- An `eslint-disable` comment covers what is reported at its own start, as in ESLint. Before, `max-len` still reported the line of a comment that disabled it.
- The error for a selector of TypeScript code in `no-restricted-syntax` names `eslint/no-restricted-syntax`.
