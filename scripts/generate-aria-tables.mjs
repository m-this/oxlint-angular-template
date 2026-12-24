// Writes rules/aria_tables.rs from aria-query and axobject-query, the packages angular-eslint reads
// its ARIA tables from. The selections are those of its `utils/is-interactive-element`.
//
//   npm install --no-save --prefix <dir> aria-query@5.3.2 axobject-query@4.1.0
//   node scripts/generate-aria-tables.mjs <dir> && cargo fmt

import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join, resolve } from 'node:path';

const VERSIONS = { 'aria-query': '5.3.2', 'axobject-query': '4.1.0' };
const OUTPUT = 'crates/oxlint_angular_template_linter/src/rules/aria_tables.rs';

const directory = resolve(process.argv[2] ?? '.');
const require = createRequire(join(directory, 'noop.js'));
for (const [name, version] of Object.entries(VERSIONS)) {
  const manifest = join(directory, 'node_modules', name, 'package.json');
  assert.equal(JSON.parse(readFileSync(manifest)).version, version, name);
}
const { aria, dom, elementRoles, roles } = require('aria-query');
const { AXObjects, AXObjectRoles, elementAXObjects } = require('axobject-query');

const concreteRoles = [...roles.entries()].filter(([, role]) => !role.abstract);
const isWidget = (role) => role.superClass.some((classes) => classes.includes('widget'));
const interactiveRoles = new Set(
  concreteRoles
    .filter(([name, role]) => name !== 'progressbar' && isWidget(role))
    .map(([name]) => name)
    .concat('toolbar'),
);
const nonInteractiveRoles = new Set(
  concreteRoles
    .filter(([name, role]) => name !== 'toolbar' && !isWidget(role))
    .map(([name]) => name)
    .concat('progressbar'),
);

const schemasWithOnly = (wanted) =>
  [...elementRoles.entries()]
    .filter(([, set]) => [...set].every((role) => wanted.has(role)))
    .map(([schema]) => schema);
const widgetObjects = new Set(
  [...AXObjects.keys()].filter((name) => AXObjects.get(name).type === 'widget'),
);
const widgetSchemas = [...elementAXObjects.entries()]
  .filter(([, objects]) => [...objects].every((object) => widgetObjects.has(object)))
  .map(([schema]) => (schema.name === 'summary' ? { ...schema, attributes: [] } : schema));
const semanticElements = [...elementAXObjects.entries()].map(([schema, objects]) => [
  schema,
  [...new Set(objects.flatMap((object) => (AXObjectRoles.get(object) ?? []).map((it) => it.name)))],
]);

const text = (value) => JSON.stringify(value);
const list = (values) => `&[${values.join(', ')}]`;
const names = (values) => list([...values].map(text));
const attributes = (schema) =>
  list(
    (schema.attributes ?? []).map(({ name, value }) => {
      const expected = value === undefined ? 'None' : `Some(${text(String(value))})`;
      return `(${text(name)}, ${expected})`;
    }),
  );
const schema = (it) => `Schema { name: ${text(it.name)}, attributes: ${attributes(it)} }`;
const unique = (values) => [...new Set(values)];
const slice = (name, type, items) =>
  `pub(super) const ${name}: &[${type}] = ${list(items)};\n`;

const properties = [...aria.entries()].map(([name, { type, values = [], allowundefined }]) => {
  assert(!values.includes('true') && !values.includes('false'), `${name} has a boolean as text`);
  const kind = { idlist: 'IdList', tokenlist: 'TokenList' }[type] ?? type[0].toUpperCase() + type.slice(1);
  return `Property { name: ${text(name)}, kind: ValueType::${kind}, values: ${names(values.map(String))}, allows_undefined: ${Boolean(allowundefined)} }`;
});

writeFileSync(
  OUTPUT,
  [
    '//! ARIA tables of aria-query 5.3.2 and axobject-query 4.1.0 (Apache-2.0), the versions',
    '//! angular-eslint 22.9.0 uses. Written by `scripts/generate-aria-tables.mjs`: do not edit.',
    '',
    '/// An element, when it has these attributes. An attribute without a value matches any.',
    'pub(super) struct Schema {',
    '    pub(super) name: &\'static str,',
    '    pub(super) attributes: &\'static [(&\'static str, Option<&\'static str>)],',
    '}',
    '',
    '#[derive(Clone, Copy)]',
    'pub(super) enum ValueType {',
    '    Boolean,',
    '    Id,',
    '    IdList,',
    '    Integer,',
    '    Number,',
    '    String,',
    '    Token,',
    '    TokenList,',
    '    Tristate,',
    '}',
    '',
    'pub(super) struct Property {',
    '    pub(super) name: &\'static str,',
    '    pub(super) kind: ValueType,',
    '    /// The tokens, booleans written as `true` and `false`.',
    '    pub(super) values: &\'static [&\'static str],',
    '    pub(super) allows_undefined: bool,',
    '}',
    '',
    slice('DOM_ELEMENTS', "&str", unique(dom.keys()).map(text)),
    slice('NON_INTERACTIVE_ROLES', '&str', [...nonInteractiveRoles].map(text)),
    slice('INTERACTIVE_ROLE_SCHEMAS', 'Schema', schemasWithOnly(interactiveRoles).map(schema)),
    slice('NON_INTERACTIVE_ROLE_SCHEMAS', 'Schema', schemasWithOnly(nonInteractiveRoles).map(schema)),
    slice('WIDGET_SCHEMAS', 'Schema', widgetSchemas.map(schema)),
    '/// Elements and the roles they have by themselves.',
    slice(
      'SEMANTIC_ELEMENTS',
      '(Schema, &[&str])',
      semanticElements.map(([it, own]) => `(${schema(it)}, ${names(own)})`),
    ),
    '/// The properties each role requires.',
    slice(
      'REQUIRED_PROPERTIES',
      '(&str, &[&str])',
      [...roles.entries()]
        .filter(([, role]) => Object.keys(role.requiredProps).length > 0)
        .map(([name, role]) => `(${text(name)}, ${names(Object.keys(role.requiredProps))})`),
    ),
    slice('PROPERTIES', 'Property', properties),
  ].join('\n'),
);
