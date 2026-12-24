# Changelog

The releases before 0.3.0 are described on [GitHub](https://github.com/m-this/oxlint-angular-template/releases).

## 0.3.0

### Added

- 25 rules for the code of `.ts` files, from `@angular-eslint/eslint-plugin`, ESLint and typescript-eslint. All are off by default. The [README](README.md#typescript) lists them.
- `eslint/max-len` and `eslint/no-restricted-syntax` are two of them. `max-len` and `no-restricted-syntax`, without `eslint/`, still check templates only: a configuration made for 0.2.0 checks the same files with the same rules.
- Fixes for `no-undef-init`, `prefer-signals` and `spaced-comment`, and a suggestion for `prefer-output-readonly`.
- `eslint-disable` comments between the attributes of a start tag, in `//` and `/* */`, which Angular accepts since 22.0.

### Changed

- An `eslint-disable` comment covers what is reported at its own start, as in ESLint. Before, `max-len` still reported the line of a comment that disabled it.
- The error for a selector of TypeScript code in `no-restricted-syntax` names `eslint/no-restricted-syntax`.
