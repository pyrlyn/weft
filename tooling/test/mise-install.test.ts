// mise treats sccache as an install dependency of cargo:cargo-nextest when sccache is pinned in
// mise.toml. A job that installs nextest without also installing sccache fails before its tests run.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, test } from "vitest";

const folder = fileURLToPath(new URL("../../.github/workflows/", import.meta.url));
const mise = readFileSync(new URL("../../mise.toml", import.meta.url), "utf8");

function missingSccache(workflow: string): string[] {
  return workflow
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line.startsWith("install_args:"))
    .filter((line) => {
      const tools = line.slice("install_args:".length).trim().split(/\s+/);
      return tools.includes("cargo:cargo-nextest") && !tools.includes("aqua:mozilla/sccache");
    });
}

describe("selective mise installs", () => {
  test("the check flags nextest installed without sccache", () => {
    assert.deepEqual(missingSccache("install_args: node pnpm rust cargo:cargo-nextest"), [
      "install_args: node pnpm rust cargo:cargo-nextest",
    ]);
    assert.deepEqual(
      missingSccache("install_args: node pnpm rust aqua:mozilla/sccache cargo:cargo-nextest"),
      [],
    );
  });

  for (const name of readdirSync(folder).filter((n) => /\.ya?ml$/.test(n))) {
    test(name + " installs sccache wherever it installs cargo-nextest", () => {
      if (!mise.includes("aqua:mozilla/sccache")) return;
      assert.deepEqual(missingSccache(readFileSync(folder + name, "utf8")), []);
    });
  }
});
