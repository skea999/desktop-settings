#!/usr/bin/env node
// Normalize cargo-cyclonedx output for deterministic release SBOMs.
// Usage: node scripts/normalize-sbom.js <input.json> <output.json> <work-dir> <timestamp> <seed>
const fs = require("node:fs");
const path = require("node:path");
const crypto = require("node:crypto");

const [inputPath, outputPath, workDir, timestamp, seed] = process.argv.slice(2);
if (!inputPath || !outputPath || !workDir || !timestamp || !seed) {
  console.error("usage: normalize-sbom.js <input.json> <output.json> <work-dir> <timestamp> <seed>");
  process.exit(2);
}

let doc;
try {
  doc = JSON.parse(fs.readFileSync(inputPath, "utf8"));
} catch (error) {
  console.error(`normalize-sbom: invalid JSON in ${inputPath}: ${error.message}`);
  process.exit(1);
}

const workPaths = new Set([workDir, path.resolve(workDir)]);
try {
  workPaths.add(fs.realpathSync(workDir));
} catch {
  // Work directory may already be gone; the lexical prefixes are enough.
}
const prefixes = [...workPaths]
  .filter(Boolean)
  .map((item) => `file://${item.replace(/\/+$/, "")}/`);
const canonicalPrefix = "file:///desktop-settings/";

function normalizeString(value) {
  let out = value;
  for (const prefix of prefixes) {
    if (out.startsWith(prefix)) {
      out = `${canonicalPrefix}${out.slice(prefix.length)}`;
    } else {
      out = out.split(prefix).join(canonicalPrefix);
    }
  }
  return out;
}

function componentKey(value) {
  return `${value?.name ?? ""}\0${value?.version ?? ""}\0${value?.["bom-ref"] ?? ""}`;
}

function walk(value) {
  if (typeof value === "string") return normalizeString(value);
  if (Array.isArray(value)) return value.map(walk);
  if (value && typeof value === "object") {
    const next = {};
    for (const [key, item] of Object.entries(value)) {
      let child = walk(item);
      if (key === "components" && Array.isArray(child)) {
        child = [...child].sort((a, b) => {
          const ka = componentKey(a);
          const kb = componentKey(b);
          return ka < kb ? -1 : ka > kb ? 1 : 0;
        });
      }
      next[key] = child;
    }
    return next;
  }
  return value;
}

doc = walk(doc);
if (doc.metadata && typeof doc.metadata === "object") {
  const date = new Date(timestamp);
  if (Number.isNaN(date.getTime())) {
    console.error(`normalize-sbom: invalid timestamp: ${timestamp}`);
    process.exit(1);
  }
  doc.metadata.timestamp = date.toISOString();
}

const digest = crypto
  .createHash("sha256")
  .update(`${seed}:${doc.metadata?.component?.name ?? ""}:${doc.metadata?.component?.version ?? ""}`)
  .digest("hex");
const uuid = `${digest.slice(0, 8)}-${digest.slice(8, 12)}-4${digest.slice(13, 16)}-a${digest.slice(17, 20)}-${digest.slice(20, 32)}`;
doc.serialNumber = `urn:uuid:${uuid}`;

fs.writeFileSync(outputPath, `${JSON.stringify(doc, null, 2)}\n`);
