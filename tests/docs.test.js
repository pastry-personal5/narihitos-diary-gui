import { existsSync, globSync, readFileSync, realpathSync } from "node:fs";
import { relative, resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { anchors, checkDocs } from "../scripts/docs-check.mjs";

const root = realpathSync.native(".");
const submodules = [
  ...readFileSync(".gitmodules", "utf8").matchAll(/^\s*path = (.+)$/gm),
].map((match) => match[1]);
// Compare the real path, because macOS also finds names with the wrong letter case.
function exists(path) {
  // Links into a Git submodule can only be checked when it is checked out.
  const submodule = submodules.find((dir) => path.startsWith(`${dir}/`));
  if (submodule && !existsSync(`${submodule}/.git`)) return true;
  try {
    return (
      relative(root, realpathSync.native(resolve(path))) === resolvePath(path)
    );
  } catch {
    return false;
  }
}
const resolvePath = (path) => relative(root, resolve(root, path));
const read = (path) => readFileSync(path, "utf8");

const check = (files) =>
  checkDocs({
    docs: Object.fromEntries(
      Object.entries(files).filter(([path]) => !path.includes("/archive/")),
    ),
    index: "docs/README.md",
    exists: (path) => path in files,
    read: (path) => files[path],
  });

describe("current documentation", () => {
  it("has working local links and anchors, and lists every doc in the index", () => {
    const files = [
      "README.md",
      "AGENTS.md",
      "assets/prompts/README.md",
      ...globSync("docs/**/*.md").filter((p) => !p.startsWith("docs/archive/")),
    ];
    expect(files.length).toBeGreaterThan(30);
    const docs = Object.fromEntries(files.map((path) => [path, read(path)]));
    expect(checkDocs({ docs, index: "docs/README.md", exists, read })).toEqual(
      [],
    );
  });
  it("matches the exact letter case of a file name", () => {
    expect(exists("docs/README.md")).toBe(true);
    expect(exists("docs/readme.md")).toBe(false);
    expect(submodules).not.toEqual([]);
  });
});

describe("documentation check", () => {
  it("reports a broken link, a broken anchor and a missing index entry", () => {
    expect(
      check({
        "docs/README.md": "[a](a.md) [old](archive/old.md#gone)",
        "docs/a.md": "# A\n\n[x](missing.md) [y](#nowhere) [z](README.md#no)",
        "docs/b.md": "# B",
        "docs/archive/old.md": "# Old\n\n[not checked](missing.md)",
      }),
    ).toEqual([
      "docs/README.md: broken anchor archive/old.md#gone",
      "docs/a.md: broken link missing.md",
      "docs/a.md: broken anchor #nowhere",
      "docs/a.md: broken anchor README.md#no",
      "docs/README.md: missing entry for docs/b.md",
    ]);
  });
  it("follows angle brackets, parentheses, tables, images and labels", () => {
    expect(
      check({
        "docs/README.md":
          "[a](<a b.md>) ![i](p(1).png)\n\n| x |\n| - |\n| [c](c.md#c-1) |\n\n[d][ref]\n\n[ref]: d%20e.md",
        "docs/a b.md": "# A",
        "docs/p(1).png": "",
        "docs/c.md": "# C\n\n# C",
        "docs/d e.md": "# D",
      }),
    ).toEqual([]);
  });
  it("ignores code and web links, and reports forms it cannot follow", () => {
    expect(
      check({
        "docs/README.md":
          '`[a](gone.md)`\n\n```md\n[b](gone.md)\n```\n\n[w](https://example.com/x#y) <https://example.com>\n\n[c][none]\n\n<a href="gone.md">d</a> <a href=gone.md>e</a>',
      }),
    ).toEqual([
      "docs/README.md: unsupported HTML link: href=gone.md>",
      "docs/README.md: undefined link label: none",
      "docs/README.md: broken link gone.md",
    ]);
  });
  it("builds the same heading anchors as GitHub", () => {
    expect([
      ...anchors(
        "# A `code` & *more*\n\n## [Link](x.md) text (R02, 2026-11-30)\n\n## Same\n\n## Same\n\nSetext\n---\n\n```\n# not a heading\n```\n",
      ),
    ]).toEqual([
      "a-code--more",
      "link-text-r02-2026-11-30",
      "same",
      "same-1",
      "setext",
    ]);
  });
});
