import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import {
  frontendViolations,
  graphViolations,
  missingRulePaths,
} from "../scripts/frontend-boundaries.mjs";
function sources(directory) {
  return readdirSync(directory, { withFileTypes: true }).flatMap((item) => {
    const path = join(directory, item.name);
    return item.isDirectory()
      ? sources(path)
      : /\.[jt]sx?$/u.test(path)
        ? [path]
        : [];
  });
}
describe("frontend dependency boundaries", () => {
  it("protects paragraph presentation, AI and editor extension seams", () => {
    for (const [file, source, reason] of [
      [
        "src/components/paragraph-review/ParagraphReviewButton.tsx",
        'import type { Bridge } from "../../application/bridge";',
        "paragraph review presentation imports an execution implementation",
      ],
      [
        "src/adapters/paragraph-review/probe.ts",
        'import { ResourceBuffer } from "../../editor/resource-buffer";',
        "paragraph AI adapter imports presentation",
      ],
      [
        "src/editor/paragraph-review.ts",
        'import { bridge } from "../adapters/tauri-bridge";',
        "paragraph editor imports AI transport or React",
      ],
    ])
      expect(frontendViolations(file, source).join("\n")).toContain(reason);
  });
  it("keeps application policy inward and feature hooks local", () => {
    const failures = sources("src").flatMap((file) =>
      frontendViolations(file, readFileSync(file, "utf8")).map(
        (reason) => `${file}: ${reason}`,
      ),
    );
    expect(failures).toEqual([]);
  });
  it("rejects implementation imports through alternate paths and all import forms", () => {
    const outer = "application imports outer implementation";
    for (const [source, reason] of [
      ['import { ResourceBuffer } from "../../editor/resource-buffer";', outer],
      [
        'export { ResourceBuffer } from "../navigation/../../editor/resource-buffer";',
        outer,
      ],
      ['const adapter = import("../../adapters/tauri-bridge");', outer],
      ['type View = import("@codemirror/view").EditorView;', outer],
      ['const React = require("react");', outer],
      ["let host: HTMLElement;", "application depends on a DOM type"],
      ['document.querySelector("main");', "application accesses a DOM global"],
    ])
      expect(
        frontendViolations("src/application/navigation/probe.ts", source).join(
          "\n",
        ),
      ).toContain(reason);
    expect(
      frontendViolations(
        "src/components/tabbed-editor/probe.ts",
        'import { useCandidateReview } from "../candidate-review/useCandidateReview";',
      ),
    ).toEqual([
      "feature imports another feature's hook: ../candidate-review/useCandidateReview",
    ]);
  });
  it("permits application contracts and explicit outer composition", () => {
    expect(
      frontendViolations(
        "src/editor/probe.ts",
        'import type { ResourceBufferPort } from "../application/editor/buffers";',
      ),
    ).toEqual([]);
    expect(
      frontendViolations(
        "src/components/useAppControllers.ts",
        'import { CodeMirrorBuffers } from "../editor/resource-buffers"; import { useAIChat } from "./ai-chat/useAIChat";',
      ),
    ).toEqual([]);
    expect(
      frontendViolations(
        "src/application/navigation/probe.ts",
        'import type { ResourceBuffers } from "../editor/buffers";',
      ),
    ).toEqual([]);
  });

  it("names only rule paths that exist", () => {
    expect(missingRulePaths()).toEqual([]);
    // From another folder none of them exist, so a stale path cannot pass unnoticed.
    expect(missingRulePaths("docs").length).toBeGreaterThan(10);
  });
  it("keeps each layer to its allowed imports and the composition root outermost", () => {
    for (const [file, source, reason] of [
      [
        "src/components/probe.ts",
        'import type { IllustratedPhotos } from "../adapters/illustrated-photos";',
        "components imports adapters",
      ],
      [
        "src/editor/probe.ts",
        'import { IllustratedPhotos } from "../adapters/illustrated-photos";',
        "editor imports adapters",
      ],
      [
        "src/editor/probe.ts",
        'import { Bitmap } from "../components/Bitmap";',
        "editor imports components",
      ],
      [
        "src/adapters/probe.ts",
        'type View = import("../editor/resource-buffer").ResourceBuffer;',
        "adapters imports editor",
      ],
      [
        "src/components/probe.ts",
        'import { appAdapters } from "../composition";',
        "imports the composition root",
      ],
    ])
      expect(frontendViolations(file, source).join("\n")).toContain(reason);
    for (const [file, source] of [
      [
        "src/composition.ts",
        'import { IllustratedPhotos } from "./adapters/illustrated-photos";',
      ],
      ["src/main.tsx", 'import { appAdapters } from "./composition";'],
      [
        "src/editor/probe.ts",
        'import type { PhotoLoader } from "../application/illustrated/photos";',
      ],
    ])
      expect(frontendViolations(file, source)).toEqual([]);
  });
  it("fails on a relative import it cannot resolve but accepts assets", () => {
    for (const source of [
      'import { gone } from "../application/gone";',
      'type Gone = import("./gone").Gone;',
      'import icon from "../assets/gone.png";',
    ])
      expect(
        frontendViolations("src/components/probe.ts", source).join("\n"),
      ).toContain("unresolved import");
    expect(
      frontendViolations(
        "src/adapters/paragraph-review/probe.ts",
        'import codex from "../../../assets/prompts/codex/review-paragraph.md?raw";',
      ),
    ).toEqual([]);
  });
  it("has no file cycles, feature loops or unrecorded feature imports", () => {
    const files = Object.fromEntries(
      sources("src").map((file) => [file, readFileSync(file, "utf8")]),
    );
    expect(graphViolations(files)).toEqual([]);
  });
  it("reports cycles, loops and an inaccurate feature list", () => {
    // Real paths, so imports resolve; the contents are replaced.
    const model = "src/application/navigation/model.ts";
    const catalog = "src/application/navigation/catalog.ts";
    const chat = "src/application/ai-chat/controller.ts";
    const check = (files, allowed) => graphViolations(files, allowed);
    expect(
      check(
        {
          [model]: 'import type { A } from "./catalog";',
          [catalog]: 'export type B = import("./model").B;',
        },
        { navigation: [] },
      ),
    ).toEqual([`file cycle: ${catalog}, ${model}`]);
    const loop = {
      [model]: 'import type { A } from "../ai-chat/controller";',
      [catalog]: "",
      [chat]: 'import type { B } from "../navigation/catalog";',
    };
    expect(
      check(loop, { navigation: ["ai-chat"], "ai-chat": ["navigation"] }),
    ).toEqual(["application feature loop: ai-chat, navigation"]);
    const line = { ...loop, [chat]: "" };
    expect(check(line, { navigation: ["ai-chat"], "ai-chat": [] })).toEqual([]);
    expect(check(line, { navigation: [], "ai-chat": [] })).toEqual([
      "navigation may not import ai-chat",
    ]);
    expect(
      check(line, { navigation: ["ai-chat", "trash"], "ai-chat": [] }),
    ).toEqual(["unused allowance: navigation -> trash"]);
    expect(check(line, { navigation: ["ai-chat"] })).toEqual([
      "feature is not listed: ai-chat",
    ]);
    expect(
      check(line, { navigation: ["ai-chat"], "ai-chat": [], gone: [] }),
    ).toEqual(["listed feature does not exist: gone"]);
  });
  it("reports a loop between component feature folders", () => {
    const explorer = "src/components/explorer/Explorer.tsx";
    const table = "src/components/explorer/SnippetTable.tsx";
    const layout = "src/components/standard-layout/ToolbarButton.tsx";
    expect(
      graphViolations(
        {
          [explorer]: 'import { T } from "../standard-layout/ToolbarButton";',
          [table]: "",
          [layout]: 'import { S } from "../explorer/SnippetTable";',
        },
        {},
      ),
    ).toEqual(["components feature loop: explorer, standard-layout"]);
  });
});
