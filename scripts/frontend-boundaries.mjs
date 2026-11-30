import { existsSync } from "node:fs";
import { cwd } from "node:process";
import { dirname, relative, resolve, sep } from "node:path";
import ts from "typescript";

const local = (path) => path.split(sep).join("/");

/** Every file or folder a rule names. A rule whose path is gone would silently check nothing. */
export const RULE_PATHS = {
  application: "src/application/",
  adapters: "src/adapters/",
  editor: "src/editor/",
  components: "src/components/",
  main: "src/main.tsx",
  composition: "src/composition.ts",
  bridge: "src/application/bridge.ts",
  buffers: "src/application/editor/buffers.ts",
  paragraphUI: "src/components/paragraph-review/",
  paragraphAI: "src/adapters/paragraph-review/",
  paragraphEditor: "src/editor/paragraph-review.ts",
  paragraphSuggestion: "src/editor/paragraph-suggestion.ts",
};
export const missingRulePaths = (root = cwd()) =>
  Object.values(RULE_PATHS).filter((path) => !existsSync(resolve(root, path)));

/** What each layer may import. The composition root may import every layer. */
const LAYERS = {
  application: ["application"],
  adapters: ["application", "adapters"],
  editor: ["application", "editor"],
  components: ["application", "editor", "components"],
};
const layerOf = (path) =>
  Object.keys(LAYERS).find((layer) => path.startsWith(RULE_PATHS[layer]));
const isRoot = (path) =>
  path === RULE_PATHS.main || path === RULE_PATHS.composition;

/** Calls `check` for static, export, type, dynamic and `require` imports. */
function eachImport(ast, check) {
  function visit(node) {
    if (
      (ts.isImportDeclaration(node) || ts.isExportDeclaration(node)) &&
      node.moduleSpecifier &&
      ts.isStringLiteral(node.moduleSpecifier)
    )
      check(node.moduleSpecifier.text);
    if (
      ts.isImportTypeNode(node) &&
      ts.isLiteralTypeNode(node.argument) &&
      ts.isStringLiteral(node.argument.literal)
    )
      check(node.argument.literal.text);
    if (
      ts.isCallExpression(node) &&
      (node.expression.kind === ts.SyntaxKind.ImportKeyword ||
        (ts.isIdentifier(node.expression) &&
          node.expression.text === "require")) &&
      node.arguments[0] &&
      ts.isStringLiteral(node.arguments[0])
    )
      check(node.arguments[0].text);
    ts.forEachChild(node, visit);
  }
  visit(ast);
}
/** `found` is false only for a relative import that matches no module or asset. */
function resolveImport(specifier, absolute, root) {
  const resolved = ts.resolveModuleName(
    specifier,
    absolute,
    {
      moduleResolution: ts.ModuleResolutionKind.Bundler,
      resolveJsonModule: true,
    },
    ts.sys,
  ).resolvedModule?.resolvedFileName;
  if (resolved) return { target: local(relative(root, resolved)), found: true };
  if (!specifier.startsWith(".")) return { target: specifier, found: true };
  // Assets such as images, styles and `?raw` text are files, not modules.
  const asset = resolve(dirname(absolute), specifier.replace(/\?.*$/u, ""));
  return { target: local(relative(root, asset)), found: existsSync(asset) };
}
const parse = (file, source) =>
  ts.createSourceFile(file, source, ts.ScriptTarget.Latest, true);

/** Resolve every import form before comparing layers, including alternate relative paths. */
export function frontendViolations(file, source, root = cwd()) {
  const absolute = resolve(root, file);
  const from = local(relative(root, absolute));
  const layer = layerOf(from);
  const application = layer === "application";
  const feature = /^src\/components\/([^/]+)\//u.exec(from)?.[1];
  const ast = parse(file, source);
  const violations = [];
  function check(specifier) {
    const { target, found } = resolveImport(specifier, absolute, root);
    if (!found) violations.push(`unresolved import: ${specifier}`);
    const targetLayer = layerOf(target);
    if (layer && targetLayer && !LAYERS[layer].includes(targetLayer))
      violations.push(`${layer} imports ${targetLayer}: ${specifier}`);
    if (!isRoot(from) && isRoot(target))
      violations.push(`imports the composition root: ${specifier}`);
    if (
      application &&
      (/^(react(?:-dom)?(?:\/|$)|@codemirror\/|@tauri-apps\/|node:)/u.test(
        specifier,
      ) ||
        (specifier.startsWith(".") &&
          !target.startsWith(RULE_PATHS.application)) ||
        /^src\/(components|adapters|editor)\//u.test(target))
    )
      violations.push(`application imports outer implementation: ${specifier}`);
    const destination = /^src\/components\/([^/]+)\/(?:.*\/)?use[^/]*$/u.exec(
      target.replace(/\.[cm]?[jt]sx?$/u, ""),
    );
    if (feature && destination && destination[1] !== feature)
      violations.push(`feature imports another feature's hook: ${specifier}`);
    const paragraphUI = from.startsWith(RULE_PATHS.paragraphUI);
    if (
      paragraphUI &&
      (/^src\/(adapters|editor)\//u.test(target) ||
        target === RULE_PATHS.bridge ||
        target === RULE_PATHS.buffers)
    )
      violations.push(
        `paragraph review presentation imports an execution implementation: ${specifier}`,
      );
    if (
      from.startsWith(RULE_PATHS.paragraphAI) &&
      /^src\/(components|editor)\//u.test(target)
    )
      violations.push(
        `paragraph AI adapter imports presentation: ${specifier}`,
      );
    if (
      (from === RULE_PATHS.paragraphEditor ||
        from === RULE_PATHS.paragraphSuggestion) &&
      (/^src\/(components|adapters)\//u.test(target) ||
        target === RULE_PATHS.bridge)
    )
      violations.push(
        `paragraph editor imports AI transport or React: ${specifier}`,
      );
  }
  eachImport(ast, check);
  function visit(node) {
    if (
      application &&
      ts.isTypeReferenceNode(node) &&
      /^(?:HTML\w*Element|Document|Window|KeyboardEvent)$/u.test(
        node.typeName.getText(ast),
      )
    )
      violations.push("application depends on a DOM type");
    if (
      application &&
      ts.isPropertyAccessExpression(node) &&
      /^(?:document|window)$/u.test(node.expression.getText(ast))
    )
      violations.push("application accesses a DOM global");
    ts.forEachChild(node, visit);
  }
  visit(ast);
  return violations;
}

/**
 * Application feature folders and the features each may import, including for types only.
 * Shared modules sit directly in `src/application`, so they are not features.
 */
export const APPLICATION_FEATURES = {
  actions: [
    "ai-chat",
    "export",
    "generation",
    "global-messages",
    "illustrated",
    "navigation",
    "trash",
  ],
  activities: [
    "ai-chat",
    "export",
    "generation",
    "global-messages",
    "paragraph-review",
  ],
  "ai-agents": [],
  "ai-chat": ["ai-agents"],
  authentic: [],
  editor: ["authentic", "candidate-review", "paragraph-review"],
  export: [],
  generation: ["ai-agents", "navigation"],
  "global-messages": [],
  illustrated: ["ai-agents", "global-messages", "navigation"],
  navigation: ["authentic", "editor", "global-messages"],
  "paragraph-review": [],
  "candidate-review": ["authentic"],
  trash: ["global-messages", "navigation"],
};

/** Strongly connected groups of two or more nodes. */
function cycles(graph) {
  const index = new Map();
  const low = new Map();
  const stack = [];
  const found = [];
  function visit(node) {
    index.set(node, index.size);
    low.set(node, index.get(node));
    stack.push(node);
    for (const next of graph.get(node) ?? []) {
      if (!index.has(next)) {
        visit(next);
        low.set(node, Math.min(low.get(node), low.get(next)));
      } else if (stack.includes(next))
        low.set(node, Math.min(low.get(node), index.get(next)));
    }
    if (low.get(node) === index.get(node)) {
      const group = stack.splice(stack.indexOf(node));
      if (group.length > 1) found.push(group.sort());
    }
  }
  for (const node of graph.keys()) if (!index.has(node)) visit(node);
  return found;
}

/** Whole-tree rules. `files` maps each source path to its text. */
export function graphViolations(
  files,
  allowed = APPLICATION_FEATURES,
  root = cwd(),
) {
  const fileGraph = new Map();
  const folderGraphs = { application: new Map(), components: new Map() };
  const featureOf = (path) =>
    /^src\/(application|components)\/([^/]+)\//u.exec(path)?.slice(1);
  for (const [file, source] of Object.entries(files)) {
    const absolute = resolve(root, file);
    const targets = new Set();
    eachImport(parse(file, source), (specifier) => {
      const { target } = resolveImport(specifier, absolute, root);
      if (target !== file && target in files) targets.add(target);
    });
    fileGraph.set(file, targets);
    const from = featureOf(file);
    if (!from) continue;
    const graph = folderGraphs[from[0]];
    if (!graph.has(from[1])) graph.set(from[1], new Set());
    for (const target of targets) {
      const to = featureOf(target);
      if (to && to[0] === from[0] && to[1] !== from[1])
        graph.get(from[1]).add(to[1]);
    }
  }
  const violations = [];
  for (const group of cycles(fileGraph))
    violations.push(`file cycle: ${group.join(", ")}`);
  for (const [layer, graph] of Object.entries(folderGraphs))
    for (const group of cycles(graph))
      violations.push(`${layer} feature loop: ${group.join(", ")}`);
  const actual = folderGraphs.application;
  for (const feature of new Set([...actual.keys(), ...Object.keys(allowed)])) {
    const uses = actual.get(feature);
    const may = allowed[feature];
    if (!uses) violations.push(`listed feature does not exist: ${feature}`);
    else if (!may) violations.push(`feature is not listed: ${feature}`);
    else {
      for (const target of uses)
        if (!may.includes(target))
          violations.push(`${feature} may not import ${target}`);
      for (const target of may)
        if (!uses.has(target))
          violations.push(`unused allowance: ${feature} -> ${target}`);
    }
  }
  return violations;
}
