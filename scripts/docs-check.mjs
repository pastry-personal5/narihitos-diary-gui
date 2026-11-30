import { GFM, parser } from "@lezer/markdown";
import { posix } from "node:path";

const markdown = parser.configure(GFM);
const MARKUP = new Set([
  "HeaderMark",
  "CodeMark",
  "EmphasisMark",
  "LinkMark",
  "StrikethroughMark",
  "URL",
  "LinkTitle",
]);

/** GitHub's heading anchors, including the numbers it adds to repeated headings. */
export function anchors(text) {
  const used = new Set();
  markdown.parse(text).iterate({
    enter(node) {
      if (!/^(ATX|Setext)Heading/.test(node.name)) return;
      let title = "";
      let from = node.from;
      node.node.cursor().iterate((child) => {
        if (!MARKUP.has(child.name)) return;
        title += text.slice(from, child.from);
        from = child.to;
      });
      title += text.slice(from, node.to);
      const slug = title
        .trim()
        .toLowerCase()
        .replace(/[^\p{L}\p{M}\p{N}_ -]/gu, "")
        .replaceAll(" ", "-");
      let anchor = slug;
      for (let n = 1; used.has(anchor); n++) anchor = `${slug}-${n}`;
      used.add(anchor);
      return false;
    },
  });
  return used;
}

/** Link destinations outside code. Forms this check cannot follow are problems, not skipped. */
export function links(text) {
  const found = [];
  const problems = [];
  const labels = new Set();
  const uses = [];
  const label = (s) => s.slice(1, -1).trim().toLowerCase();
  markdown.parse(text).iterate({
    enter(node) {
      const source = text.slice(node.from, node.to);
      if (["Link", "Image", "LinkReference"].includes(node.name)) {
        const url = node.node.getChild("URL");
        const name = node.node.getChild("LinkLabel");
        if (url)
          found.push(text.slice(url.from, url.to).replace(/^<(.*)>$/, "$1"));
        if (name) {
          const key = label(text.slice(name.from, name.to));
          if (node.name === "LinkReference") labels.add(key);
          else if (key) uses.push(key);
        }
      } else if (/^(HTMLTag|HTMLBlock)$/.test(node.name))
        for (const [link, , quoted] of source.matchAll(
          /\s(href|src)\s*=\s*(?:"([^"]*)"|\S*)/gi,
        ))
          if (quoted === undefined)
            problems.push(`unsupported HTML link: ${link.trim()}`);
          else found.push(quoted);
    },
  });
  for (const use of uses)
    if (!labels.has(use)) problems.push(`undefined link label: ${use}`);
  return { found, problems };
}

/**
 * Checks local links, heading anchors and index entries.
 * `docs` maps each current document's path to its text; `exists` and `read` also cover archived targets.
 */
export function checkDocs({ docs, index, exists, read }) {
  const problems = [];
  const indexed = new Set([index]);
  for (const [file, text] of Object.entries(docs)) {
    const result = links(text);
    problems.push(...result.problems.map((problem) => `${file}: ${problem}`));
    for (const link of result.found) {
      if (/^[a-z][a-z\d+.-]*:/i.test(link)) continue;
      const [path, anchor] = decodeURIComponent(link).split("#");
      const target = path
        ? posix.normalize(posix.join(posix.dirname(file), path))
        : file;
      if (path.startsWith("/") || !exists(target)) {
        problems.push(`${file}: broken link ${link}`);
        continue;
      }
      if (file === index) indexed.add(target);
      if (anchor === undefined) continue;
      if (!target.endsWith(".md") || !anchors(read(target)).has(anchor))
        problems.push(`${file}: broken anchor ${link}`);
    }
  }
  for (const file of Object.keys(docs))
    if (file.startsWith("docs/") && !indexed.has(file))
      problems.push(`${index}: missing entry for ${file}`);
  return problems;
}
