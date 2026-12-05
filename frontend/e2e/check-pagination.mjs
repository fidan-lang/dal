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

const source = new URL(
  "../src/lib/components/Pagination.svelte",
  import.meta.url,
);
const directory = mkdtempSync(
  fileURLToPath(
    new URL("../node_modules/.pagination-regression-", import.meta.url),
  ),
);
const modulePath = path.join(directory, "Pagination.mjs");
try {
  const { js } = compile(readFileSync(source, "utf8"), {
    filename: fileURLToPath(source),
    generate: "server",
  });
  writeFileSync(modulePath, js.code);
  const { default: Pagination } = await import(pathToFileURL(modulePath).href);
  for (const [page, pages, previousDisabled, nextDisabled] of [
    [1, 3, true, false],
    [2, 3, false, false],
    [3, 3, false, true],
    [4, 3, false, true],
    [99, 3, false, true],
  ]) {
    const { body } = render(Pagination, {
      props: { total: pages * 25, page, pages, onchange: () => {} },
    });
    for (const [label, expected] of [
      ["Previous page", previousDisabled],
      ["Next page", nextDisabled],
    ]) {
      const button = body.match(
        new RegExp(`<button\\b(?=[^>]*aria-label="${label}")[^>]*>`),
      )?.[0];
      assert(button, `Missing ${label} button`);
      assert.equal(
        /\sdisabled(?:\s|=|>)/.test(button),
        expected,
        `${label} on page ${page}/${pages}`,
      );
    }
  }
  for (const pages of [0, 1]) {
    const { body } = render(Pagination, {
      props: { total: pages, page: 1, pages, onchange: () => {} },
    });
    assert(
      !body.includes("<nav"),
      "No pagination is needed for zero or one page",
    );
  }
} finally {
  rmSync(modulePath, { force: true });
  rmdirSync(directory);
}
console.log(
  "Pagination boundary regressions passed using the actual Svelte component.",
);
