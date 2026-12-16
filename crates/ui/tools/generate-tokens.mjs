// Generates styles/tokens.css from design/tokens.json (the design system's source of truth).
// Usage: npm run tokens
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const SOURCE = new URL("../design/tokens.json", import.meta.url);
const TARGET = new URL("../styles/tokens.css", import.meta.url);

const resolve = (value) => value.replace(/\{([\w-]+)\}/g, "var(--$1)");

const isThemed = (token) => typeof token.value === "object";

const declaration = (token, theme) =>
  `  --${token.name}: ${resolve(isThemed(token) ? token.value[theme] : token.value)};`;

export function tokensToCss(tokens) {
  const themed = [...tokens.color.tokens, ...tokens.shadow.tokens];
  const fixed = [...tokens.spacing.tokens, ...tokens.radius.tokens, ...tokens.size.tokens];
  const families = Object.entries(tokens.type.families).map(([name, value]) => `  --font-${name}: ${value};`);

  const light = [
    "  color-scheme: light;",
    ...themed.map((t) => declaration(t, "light")),
    ...fixed.map((t) => declaration(t, "light")),
    ...families,
  ];
  const dark = ["  color-scheme: dark;", ...themed.filter(isThemed).map((t) => declaration(t, "dark"))];

  return [
    "/* Generated from design/tokens.json by tools/generate-tokens.mjs. Do not edit. */",
    ":root {",
    ...light,
    "}",
    "",
    ':root[data-theme="dark"] {',
    ...dark,
    "}",
    "",
  ].join("\n");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  writeFileSync(TARGET, tokensToCss(JSON.parse(readFileSync(SOURCE, "utf8"))));
}
