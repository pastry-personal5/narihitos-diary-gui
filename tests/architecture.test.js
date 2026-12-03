import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync } from "node:fs";
import { describe, expect, it } from "vitest";

const metadata = JSON.parse(
  execFileSync(
    "cargo",
    [
      "metadata",
      "--manifest-path",
      "src-tauri/Cargo.toml",
      "--no-deps",
      "--format-version",
      "1",
    ],
    { encoding: "utf8" },
  ),
);
const allowed = {
  "agent-connectors": [],
  "diary-domain": [],
  "diary-application": ["diary-domain"],
  "diary-logging": ["diary-application"],
  "diary-infrastructure": [
    "agent-connectors",
    "diary-application",
    "diary-domain",
    "diary-logging",
  ],
  "diary-api": ["diary-application", "diary-domain"],
  "diary-server": [
    "diary-application",
    "diary-infrastructure",
    "diary-api",
    "diary-logging",
  ],
  "diary-client": ["diary-application", "diary-logging"],
};

describe("scaffold assembly", () => {
  it("selects all workspace packages in the unchanged Cargo gate", () => {
    expect(metadata.packages.map((p) => p.name).sort()).toEqual(
      Object.keys(allowed).sort(),
    );
    expect([...metadata.workspace_default_members].sort()).toEqual(
      [...metadata.workspace_members].sort(),
    );
    for (const name of ["diary-client", "diary-server"]) {
      const pkg = metadata.packages.find((p) => p.name === name);
      expect(
        pkg.targets.some(
          (target) => target.kind.includes("bin") && target.name === name,
        ),
      ).toBe(true);
    }
  });

  it("keeps every dependency kind pointing inward", () => {
    for (const pkg of metadata.packages) {
      for (const dep of pkg.dependencies) {
        if (dep.name.startsWith("diary-") || Object.hasOwn(allowed, dep.name))
          expect(allowed[pkg.name]).toContain(dep.name);
        else if (["diary-domain", "diary-application"].includes(pkg.name))
          expect(
            pkg.name === "diary-domain"
              ? ["unicode-normalization", "pulldown-cmark"]
              : [],
          ).toContain(dep.name);
      }
    }
  });

  it("builds the vendored alt-ai archive as a dependency, not a member", () => {
    expect(metadata.workspace_members.some((id) => id.includes("alt-ai"))).toBe(
      false,
    );
    // Cargo makes path dependencies inside the workspace directory members even when
    // excluded, so the archive is vendored outside `src-tauri`.
    const infrastructure = readFileSync(
      "src-tauri/crates/diary-infrastructure/Cargo.toml",
      "utf8",
    );
    expect(infrastructure).toContain('path = "../../../vendor/alt-ai-1.1.0"');
  });

  it("keeps the standalone connector and workspace on the release version", () => {
    const app = JSON.parse(readFileSync("package.json", "utf8"));
    for (const pkg of metadata.packages) expect(pkg.version).toBe(app.version);
    expect(
      execFileSync("node", ["scripts/check-versions.mjs"], {
        encoding: "utf8",
      }).trim(),
    ).toBe("Version v1.0.0");
  });
});

describe("explicit command permission boundary", () => {
  const expected = [
    "connect_server",
    "get_status",
    "open_session",
    "heartbeat_session",
    "close_session",
    "get_settings",
    "reload_settings",
    "reveal_configuration_folder",
    "get_user_settings",
    "update_user_settings",
    "get_job",
    "list_jobs",
    "cancel_job",
    "subscribe_events",
    "get_app_metadata",
    "log_client_event",
    "get_symbol",
    "get_calendar",
    "list_agents",
    "check_agent",
    "open_chat",
    "send_chat",
    "get_chat",
    "close_chat",
    "start_generation",
    "get_generation",
    "read_candidate",
    "discard_generation",
    "start_candidate_review",
    "decide_candidate_review",
    "end_candidate_review",
    "read_source",
    "save_source",
    "preview_source_delete",
    "confirm_source_delete",
    "list_source_deletions",
    "start_export",
    "confirm_export",
    "abandon_export",
    "list_exports",
    "confirm_abandon_export",
    "import_date",
    "list_sources",
    "resolve_source_time",
    "list_image_engines",
    "check_image_engine",
    "list_illustrated",
    "read_illustrated",
    "create_illustrated",
    "delete_illustrated",
    "read_illustrated_photo",
    "get_illustrated_candidates",
    "update_illustrated_candidates",
    "read_illustrated_candidate_photo",
    "list_authentic",
    "load_authentic",
    "save_authentic",
    "create_empty_authentic",
    "refresh_authentic",
    "get_operation",
    "watch_close",
    "finish_close",
    "activities_window",
  ].sort();
  const main = readFileSync("src-tauri/src/main.rs", "utf8");
  // Command wrappers live in src-tauri/src/commands/; main.rs keeps window commands and the handler.
  const commands = [
    main,
    ...readdirSync("src-tauri/src/commands")
      .filter((f) => f.endsWith(".rs") && !f.startsWith("._"))
      .map((f) => readFileSync(`src-tauri/src/commands/${f}`, "utf8")),
  ].join("\n");
  const build = readFileSync("src-tauri/build.rs", "utf8");
  const config = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"));
  const capability = JSON.parse(
    readFileSync("src-tauri/capabilities/main.json", "utf8"),
  );
  it("matches manifest, invoke handler and individual permissions exactly", () => {
    const manifest = [...build.matchAll(/"([a-z_]+)"/gu)]
      .map((m) => m[1])
      .sort();
    const handler = main
      .match(/generate_handler!\[([^\]]+)\]/u)[1]
      .split(",")
      .map((v) => v.trim().split("::").at(-1))
      .filter(Boolean)
      .sort();
    expect(manifest).toEqual(expected);
    expect(handler).toEqual(expected);
    expect(
      capability.permissions
        .map((p) => p.replace(/^allow-/u, "").replaceAll("-", "_"))
        .sort(),
    ).toEqual(expected);
    expect(
      [
        ...commands.matchAll(
          /#\[tauri::command\]\s*(?:pub )?(?:async )?fn ([a-z_]+)/gu,
        ),
      ]
        .map((m) => m[1])
        .sort(),
    ).toEqual(expected);
  });
  it("selects only the main local capability and grants no generic access", () => {
    expect(config.app.security.capabilities).toEqual(["main"]);
    expect(capability.local).toBe(true);
    expect(capability.windows).toEqual(["main"]);
    expect(capability.remote).toBeUndefined();
    expect(config.app.security.csp).toContain(
      "connect-src ipc: http://ipc.localhost",
    );
    expect(config.app.security.csp).not.toContain("127.0.0.1");
    expect(
      expected.some((name) => /shell|file|http|execute|proxy/u.test(name)),
    ).toBe(false);
  });
  it("checks formatting across all workspace members as part of the full gate", () => {
    expect(() =>
      execFileSync(
        "cargo",
        ["fmt", "--manifest-path", "src-tauri/Cargo.toml", "--all", "--check"],
        { stdio: "pipe" },
      ),
    ).not.toThrow();
  });
});

it("keeps fixture composition opt-in with no alternate public admission command", () => {
  for (const path of [
    "src-tauri/Cargo.toml",
    "src-tauri/crates/diary-api/Cargo.toml",
    "src-tauri/crates/diary-server/Cargo.toml",
  ]) {
    const manifest = readFileSync(path, "utf8");
    expect(manifest).toContain("scaffold-smoke =");
    expect(manifest).not.toMatch(/default\s*=\s*\[[^\]]*scaffold-smoke/u);
  }
  for (const path of [
    "src-tauri/src/main.rs",
    "src-tauri/crates/diary-api/src/lib.rs",
  ]) {
    expect(readFileSync(path, "utf8")).toMatch(
      /#\[cfg\(feature = "scaffold-smoke"\)\]\s*mod (native_smoke|smoke);/u,
    );
  }
});

it("keeps job kind strings equal on server, bridge and client", () => {
  const block = (path, start) => {
    const text = readFileSync(path, "utf8");
    const from = text.indexOf(start);
    expect(from, `${path}: ${start}`).toBeGreaterThanOrEqual(0);
    return text.slice(from, text.indexOf("}", from));
  };
  const server = [
    ...block(
      "src-tauri/crates/diary-api/src/jobs.rs",
      "kind: match job.kind {",
    ).matchAll(/=> "([a-z_]+)"/gu),
  ].map((m) => m[1]);
  const bridge = [
    ...block("src-tauri/src/bridge/types.rs", "pub enum JobKind {")
      .slice("pub enum JobKind {".length)
      .matchAll(/^\s*([A-Z][A-Za-z]*),/gmu),
  ].map((m) => m[1].replace(/(?<!^)([A-Z])/gu, "_$1").toLowerCase());
  const client = [
    ...block("src/application/jobs.ts", "export const JOB_KINDS = [")
      .replace(/\] as const.*/su, "")
      .matchAll(/"([a-z_]+)"/gu),
  ].map((m) => m[1]);
  expect(server).toHaveLength(9);
  expect(bridge).toEqual(server);
  expect(client).toEqual(server);
});

it("keeps the closed lane list equal on server, bridge and client", () => {
  const server = readFileSync("src-tauri/crates/diary-api/src/jobs.rs", "utf8");
  const bridge = readFileSync("src-tauri/src/bridge/types.rs", "utf8");
  const client = readFileSync("src/application/jobs.ts", "utf8");
  for (const [name, variant] of [
    ["agent", "Agent"],
    ["image", "Image"],
  ]) {
    expect(server).toContain(`Lane::${variant} => "${name}"`);
    expect(bridge).toMatch(
      new RegExp(`pub enum Lane \\{[^}]*${variant}`, "su"),
    );
    expect(client).toMatch(new RegExp(`JOB_LANES = \\[[^\\]]*"${name}"`, "su"));
  }
});
