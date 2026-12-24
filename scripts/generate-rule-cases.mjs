// Writes the cases of the rules for TypeScript code: those of the test suites of angular-eslint,
// ESLint and typescript-eslint, with what ESLint reports on each once it is TypeScript.
//
//   npm install --no-save --prefix <dir> esbuild eslint@10.17.0 typescript@6.0.3 \
//     @angular-eslint/eslint-plugin@22.9.0 @angular-eslint/utils@22.9.0 \
//     @typescript-eslint/eslint-plugin@8.77.0 @typescript-eslint/parser@8.77.0
//   git clone --depth 1 -b v22.9.0 https://github.com/angular-eslint/angular-eslint <dir>/angular-eslint
//   git clone --depth 1 -b v10.17.0 https://github.com/eslint/eslint <dir>/eslint
//   git clone --depth 1 -b v8.77.0 https://github.com/typescript-eslint/typescript-eslint <dir>/typescript-eslint
//   node scripts/generate-rule-cases.mjs <dir> [--all]
//
// typescript-eslint makes 16,000 cases of naming-convention out of lists of names. Without `--all`,
// one out of 29 is kept.

import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const OUTPUT = 'crates/oxlint_angular_template_linter/tests/cases';
const ANGULAR = [
  'component-class-suffix',
  'component-selector',
  'contextual-lifecycle',
  'directive-class-suffix',
  'directive-selector',
  'no-empty-lifecycle-method',
  'no-input-rename',
  'no-inputs-metadata-property',
  'no-output-native',
  'no-output-on-prefix',
  'no-output-rename',
  'no-outputs-metadata-property',
  'prefer-inject',
  'prefer-on-push-component-change-detection',
  'prefer-output-emitter-ref',
  'prefer-output-readonly',
  'prefer-signals',
  'prefer-standalone',
  'use-lifecycle-interface',
  'use-pipe-transform-interface',
];
/** A prime, so as not to follow the lists the cases are made of. */
const NAMING_STEP = process.argv.includes('--all') ? 1 : 29;
const CORE = ['max-len', 'no-restricted-syntax', 'no-undef-init', 'spaced-comment'];
const NAMING = [
  'accessor',
  'autoAccessor',
  'class',
  'classicAccessor',
  'default',
  'enum',
  'enumMember',
  'function',
  'interface',
  'method',
  'parameter',
  'parameterProperty',
  'property',
  'typeAlias',
  'typeParameter',
  'variable',
];

const directory = resolve(process.argv[2] ?? '.');
const require = createRequire(join(directory, 'noop.js'));
const { build } = require('esbuild');
const { Linter } = require('eslint');
const parser = require('@typescript-eslint/parser');
const plugins = {
  '@angular-eslint': require('@angular-eslint/eslint-plugin'),
  '@typescript-eslint': require('@typescript-eslint/eslint-plugin'),
};

// The suites give their cases to a RuleTester: this one keeps them
const collected = [];
globalThis.collectCases = (cases) => collected.push(...cases.valid, ...cases.invalid);
globalThis.describe = (_, define) => define();
globalThis.it = () => {};
const COLLECTOR = `
  class RuleTester { run(name, rule, cases) { globalThis.collectCases(cases); } }
  module.exports = Object.assign(RuleTester, { RuleTester, noFormat: String.raw, default: RuleTester });
`;
const EMPTY = 'module.exports = { getFixturesRootDir: () => ".", getEnumNames: () => [] };';
const collector = {
  name: 'collector',
  setup({ onResolve, onLoad }) {
    const namespace = 'collector';
    const redirect = (filter, path) =>
      onResolve({ filter }, ({ kind }) => (kind === 'entry-point' ? undefined : { path, namespace }));
    redirect(/rule-tester/, 'collector');
    redirect(/\/(src|lib)\/rules\/[a-z-]*[^s]$|\/RuleTester$|\/\.\.\/util$/, 'empty');
    onLoad({ filter: /^collector$/, namespace }, () => ({ contents: COLLECTOR }));
    onLoad({ filter: /^empty$/, namespace }, () => ({ contents: EMPTY }));
  },
};
const bundles = mkdtempSync(join(tmpdir(), 'rule-cases-'));

async function load(entry) {
  const outfile = join(bundles, entry.replaceAll(/[/.]/g, '-') + '.cjs');
  await build({
    entryPoints: [join(directory, entry)],
    outfile,
    bundle: true,
    platform: 'node',
    format: 'cjs',
    logLevel: 'error',
    external: ['jiti', 'jiti/package.json'],
    alias: {
      '@angular-eslint/test-utils': join(directory, 'angular-eslint/packages/test-utils/src/index.ts'),
      '@angular-eslint/utils': require.resolve('@angular-eslint/utils'),
      '@typescript-eslint/utils': require.resolve('@typescript-eslint/utils'),
    },
    plugins: [collector],
  });
  collected.length = 0;
  const { valid = [], invalid = [] } = require(outfile);
  return [...collected, ...valid, ...invalid];
}

const linter = new Linter({ configType: 'flat' });

/** What ESLint reports, or null for what is not TypeScript or needs its types. */
function lint(rule, code, options) {
  const config = {
    files: ['**/*.ts'],
    languageOptions: { parser, sourceType: 'module' },
    linterOptions: { noInlineConfig: true, reportUnusedDisableDirectives: 'off' },
    plugins,
    rules: { [rule]: ['error', ...options] },
  };
  let messages;
  try {
    messages = linter.verify(code, [config], { filename: 'a.ts' });
  } catch (error) {
    if (/type information|parserServices/.test(error.message)) return null;
    throw error;
  }
  if (messages.some((message) => message.fatal)) return null;
  const starts = [0];
  for (const match of code.matchAll(/\r\n|[\r\n\u{2028}\u{2029}]/gu)) {
    starts.push(match.index + match[0].length);
  }
  const offset = (line, column) =>
    Buffer.byteLength(code.slice(0, starts[line - 1] + column - 1), 'utf8');
  const ours = messages.filter((message) => message.ruleId === rule);
  const reports = ours.map((message) => [
    message.message,
    offset(message.line, message.column),
    offset(message.endLine ?? message.line, message.endColumn ?? message.column),
  ]);
  return reports.sort((a, b) => a[1] - b[1] || a[2] - b[2] || (a[0] < b[0] ? -1 : 1));
}

/** What esquery does with the selectors that ESLint's own cases do not have. */
const CODE = [
  "import { a as b } from 'c'; export default class A<T> extends B<T> implements C { @D() private readonly e?: string = 'f'; static async *g(h: number, ...i: any[]) { await h; } }",
  "const [, a, { b = 1, ...c }] = d as unknown as E; for (const f of [1, , 'g']) { if (f) continue; else label: do {} while (a?.b.c!); }",
  "enum A { B = 1, 'c-d' = 0x10 } namespace E { type F = { [key: string]: G<1>['h'] } | `i${J}`; } declare module 'k' { function l(this: M): asserts this is N; }",
  "router.navigate(['a', b]); router.navigateByUrl('/c'); router.navigateByUrl(`/d/${e}`); router.navigate(f); const routes = [{ path: 'g', redirectTo: `h` }, { path: i }]",
  "@Component({ changeDetection: ChangeDetectionStrategy.Default }) class A { a = async () => {}; async b() { await c; } d = new.target; e = /f/gi.test('g\\n') ? 1n : -2.50; }",
  "try { throw new Error('a', { cause: null }) } catch { debugger } switch (b) { case 1: case 'c': break; default: (d, e) } tag`f${g}h`; function k(l = 1) {} function m() {}",
];
const SELECTORS = [
  "MemberExpression[object.name='ChangeDetectionStrategy'][property.name!='OnPush']",
  ':function[async=true]',
  'AwaitExpression',
  'TSAsExpression > TSAsExpression.expression > TSUnknownKeyword.typeAnnotation',
  'CallExpression[callee.property.name=/^(navigate|createUrlTree)$/] > ArrayExpression.arguments',
  "CallExpression[callee.property.name='navigateByUrl'] > :matches(Literal, TemplateLiteral).arguments",
  'Property[key.name=/^(path|redirectTo)$/] > :matches(Literal, TemplateLiteral).value',
  '*',
  ':statement',
  ':declaration',
  ':pattern',
  ':expression',
  ':first-child',
  ':last-child',
  ':nth-child(2)',
  ':nth-last-child(2)',
  'Literal ~ *',
  '* + Identifier',
  ':not(:expression, :statement)',
  ':has(> Literal)',
  'ClassBody:has(AwaitExpression)',
  '.body.body',
  '.typeAnnotation.typeAnnotation',
  '[value]',
  '[optional]',
  '[raw]',
  '[body.length>0]',
  '[params.length=0]',
  '[params.length>=1][params.0.type=Identifier]',
  '[name.length<=1]',
  '[value>1]',
  "[value<'g']",
  '[value=1]',
  '[value!=1]',
  "[value='1']",
  '[value=null]',
  '[value=type(string)]',
  '[value!=type(undefined)]',
  '[value!=/[a-z]/]',
  '[operator]',
  '[name=/^[A-Z]$/i]',
  '[parent.type=CallExpression]',
  '[parent.parent.kind=const]',
  '[regex.flags=/g/]',
  '[static=true][kind=method]',
  '[computed=false][optional=false]',
  '[accessibility=private]',
  'identifier',
  '#Identifier[name=a]',
  'TSTypeParameterInstantiation > .params',
  'ImportSpecifier > Identifier.imported',
  'VariableDeclarator[id.elements.1.name=a]',
  'ForOfStatement ArrayExpression[elements.length=3]',
];
const own = CODE.flatMap((code) => SELECTORS.map((selector) => ({ code, options: [selector] })));

function write(name, rule, cases, isOwn = false) {
  const seen = new Set();
  const lines = [];
  const left = [];
  for (const item of cases) {
    const { code, options = [], errors } = typeof item === 'string' ? { code: item } : item;
    const key = JSON.stringify([code, options]);
    if (seen.has(key)) continue;
    seen.add(key);
    const reports = lint(rule, code, options);
    if (reports === null) {
      left.push(key);
      continue;
    }
    const expected = Array.isArray(errors) ? errors.length : (errors ?? 0);
    if (reports.length !== expected && !isOwn) {
      console.log(name + ': ' + expected + ' expected, ' + reports.length + ' here: ' + key);
    }
    lines.push(JSON.stringify({ code, options, reports }));
  }
  writeFileSync(join(OUTPUT, name + '.json'), '[\n' + lines.join(',\n') + '\n]\n');
  console.log(name + ': ' + lines.length + ' cases, ' + left.length + ' left out');
}

mkdirSync(OUTPUT, { recursive: true });
for (const name of ANGULAR) {
  const entry = 'angular-eslint/packages/eslint-plugin/tests/rules/' + name + '/cases.ts';
  write(name, '@angular-eslint/' + name, await load(entry));
}
for (const name of CORE) {
  write(name, name, await load('eslint/tests/lib/rules/' + name + '.js'));
}
write('selectors', 'no-restricted-syntax', own, true);
const suite = 'typescript-eslint/packages/eslint-plugin/tests/rules/naming-convention/';
const naming = await load(suite + 'naming-convention.test.ts');
const generated = [];
for (const name of NAMING) {
  generated.push(...(await load(suite + 'cases/' + name + '.test.ts')));
}
naming.push(...generated.filter((_, index) => index % NAMING_STEP === 0));
write('naming-convention', '@typescript-eslint/naming-convention', naming);
rmSync(bundles, { recursive: true });
