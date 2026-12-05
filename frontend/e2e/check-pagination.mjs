import assert from "node:assert/strict";
import {
  mkdtempSync,
  readFileSync,
  rmdirSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { compile } from "svelte/compiler";
import { render } from "svelte/server";

const directory = mkdtempSync(
  fileURLToPath(
    new URL("../node_modules/.pagination-regression-", import.meta.url),
  ),
);
const files = [];
function writeModule(name, code) {
  const file = path.join(directory, `${name}.mjs`);
  files.push(file);
  writeFileSync(file, code);
  return pathToFileURL(file).href;
}
function compileComponent(name, sourcePath, aliases = {}) {
  const source = new URL(sourcePath, import.meta.url);
  let {
    js: { code },
  } = compile(readFileSync(source, "utf8"), {
    filename: fileURLToPath(source),
    generate: "server",
  });
  for (const [specifier, replacement] of Object.entries(aliases)) {
    code = code
      .replaceAll(JSON.stringify(specifier), JSON.stringify(replacement))
      .replaceAll(`'${specifier}'`, JSON.stringify(replacement));
  }
  return writeModule(name, code);
}
function assertButtons(body, previousDisabled, nextDisabled, context) {
  for (const [label, expected] of [
    ["Previous page", previousDisabled],
    ["Next page", nextDisabled],
  ]) {
    const button = body.match(
      new RegExp(`<button\\b(?=[^>]*aria-label="${label}")[^>]*>`),
    )?.[0];
    assert(button, `Missing ${label} button: ${context}`);
    assert.equal(
      /\sdisabled(?:\s|=|>)/.test(button),
      expected,
      `${label} on ${context}`,
    );
  }
}
try {
  const paginationUrl = compileComponent(
    "Pagination",
    "../src/lib/components/Pagination.svelte",
  );
  const { default: Pagination } = await import(paginationUrl);
  for (const [page, pages, previousDisabled, nextDisabled] of [
    [1, 3, true, false],
    [2, 3, false, false],
    [3, 3, false, true],
    [4, 3, false, true],
    [99, 3, false, true],
    [2, 1, false, true],
    [2, 0, false, true],
  ]) {
    const { body } = render(Pagination, {
      props: { total: pages * 25, page, pages, onchange: () => {} },
    });
    assertButtons(
      body,
      previousDisabled,
      nextDisabled,
      `page ${page}/${pages}`,
    );
  }
  for (const pages of [0, 1]) {
    const { body } = render(Pagination, {
      props: { total: pages, page: 1, pages, onchange: () => {} },
    });
    assert(
      !body.includes("<nav"),
      "No pagination is needed on the only/empty first page",
    );
  }

  // Navigation is not invoked during SSR; cards must not render for an empty page.
  const navigation = writeModule(
    "navigation",
    "export function goto(){throw new Error('Unexpected SSR navigation')} export const page={url:new URL('http://localhost/')};",
  );
  const display = writeModule(
    "display",
    "export function formatNumber(value){return String(value)} export default function PackageCard(){throw new Error('Unexpected card on empty page')}",
  );
  const aliases = {
    "$app/navigation": navigation,
    "$app/state": navigation,
    "$lib/utils": display,
    "$lib/components/PackageCard.svelte": display,
    "$lib/components/Pagination.svelte": paginationUrl,
  };
  for (const route of ["packages", "search"]) {
    const { default: Page } = await import(
      compileComponent(route, `../src/routes/${route}/+page.svelte`, aliases)
    );
    for (const [page, pages, total] of [
      [4, 3, 60],
      [2, 1, 1],
      [2, 0, 0],
    ]) {
      const { body } = render(Page, {
        props: {
          data: {
            items: [],
            total,
            page,
            pages,
            per_page: 20,
            q: "fixture",
            category: "",
          },
        },
      });
      assertButtons(body, false, true, `${route} empty page ${page}/${pages}`);
      if (total > 0) assert(body.includes("No packages on this page."));
    }
  }
} finally {
  for (const file of files) rmSync(file, { force: true });
  rmdirSync(directory);
}
console.log(
  "Pagination component and actual empty result pages preserve safe navigation.",
);
