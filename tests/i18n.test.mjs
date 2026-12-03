import assert from "node:assert/strict";
import { test } from "node:test";
import { build } from "esbuild";

// Dictionary parity: every language must cover exactly the same keys. A key
// present only in EN means that branch of the UI is silently English for RU/ZH
// users, which is the failure mode that is easiest to miss by eye.
globalThis.window = { setTimeout, clearTimeout, setInterval, clearInterval };
const bundled = await build({
  stdin: { contents: 'export { __DICTS } from "./src/i18n";', resolveDir: process.cwd() },
  bundle: true, write: false, platform: "node", format: "esm",
});
const { __DICTS } = await import(
  `data:text/javascript;base64,${Buffer.from(bundled.outputFiles[0].text).toString("base64")}`
);

const langs = Object.keys(__DICTS);

test("every language ships the same key set", () => {
  const en = new Set(Object.keys(__DICTS.en));
  for (const lang of langs) {
    const keys = new Set(Object.keys(__DICTS[lang]));
    const missing = [...en].filter((k) => !keys.has(k));
    assert.deepEqual(missing, [], `${lang} is missing keys: ${missing.slice(0, 10).join(", ")}`);
    const extra = [...keys].filter((k) => !en.has(k));
    assert.deepEqual(extra, [], `${lang} has keys EN lacks: ${extra.slice(0, 10).join(", ")}`);
  }
});

test("no translation is left empty or identical to its key", () => {
  for (const lang of langs) {
    for (const [key, value] of Object.entries(__DICTS[lang])) {
      assert.ok(value.trim().length > 0, `${lang}/${key} is empty`);
      assert.notEqual(value, key, `${lang}/${key} was never translated`);
    }
  }
});

test("placeholders survive translation", () => {
  const holders = (s) => [...(s ?? "").matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();
  for (const [key, en] of Object.entries(__DICTS.en)) {
    for (const lang of langs) {
      if (lang === "en") continue;
      assert.deepEqual(
        holders(__DICTS[lang][key]),
        holders(en),
        `${lang}/${key} placeholder mismatch`,
      );
    }
  }
});

test("Chinese dictionary is actually Chinese", () => {
  const han = /[一-鿿]/;
  const translated = Object.values(__DICTS.zh).filter((v) => han.test(v)).length;
  const total = Object.keys(__DICTS.zh).length;
  // Brand names, ISO codes and symbol-only strings legitimately stay Latin.
  assert.ok(
    translated / total > 0.85,
    `only ${translated}/${total} zh strings contain Han characters`,
  );
});
