#!/usr/bin/env node
// Render a deterministic third-party notice table from `cargo metadata` JSON.
// Usage: cargo metadata --locked --format-version 1 | \
//          node scripts/render-third-party-notices.js <output.md>
const fs = require("node:fs");

const [outputPath] = process.argv.slice(2);
if (!outputPath) {
  console.error("usage: render-third-party-notices.js <output.md>");
  process.exit(2);
}

function clean(value) {
  return String(value ?? "-")
    .replace(/\r?\n/g, " ")
    .replace(/\|/g, "\\|")
    .replace(/\s+/g, " ")
    .trim() || "-";
}

const raw = fs.readFileSync(0, "utf8");
let metadata;
try {
  metadata = JSON.parse(raw);
} catch (error) {
  console.error(`render-third-party-notices: invalid cargo metadata JSON: ${error.message}`);
  process.exit(1);
}

const packages = (metadata.packages || [])
  .filter((pkg) => pkg.source)
  .sort((a, b) => {
    const ka = `${a.name}\0${a.version}\0${a.source}`;
    const kb = `${b.name}\0${b.version}\0${b.source}`;
    return ka < kb ? -1 : ka > kb ? 1 : 0;
  });

const lines = [
  "# Third-party notices",
  "",
  "Generated from the locked Cargo metadata for desktop-settings. The license",
  "allowlist is enforced by `cargo deny check licenses`. License expressions and",
  "crate author copyright metadata are recorded below; full license texts are",
  "not vendored in this bundle and remain available from each upstream package",
  "distribution and the generated CycloneDX SBOM files. This compact bundle is",
  "metadata-only and does not replace upstream license files.",
  "",
  "| Crate | Version | License | Copyright | Repository |",
  "|-------|---------|---------|-----------|------------|",
];

for (const pkg of packages) {
  const license = pkg.license || (pkg.license_file ? `see ${pkg.license_file}` : "see crate metadata");
  const authors = Array.isArray(pkg.authors) && pkg.authors.length > 0 ? pkg.authors.join("; ") : "-";
  lines.push(`| ${clean(pkg.name)} | ${clean(pkg.version)} | ${clean(license)} | ${clean(authors)} | ${clean(pkg.repository)} |`);
}

fs.writeFileSync(outputPath, `${lines.join("\n")}\n`);
