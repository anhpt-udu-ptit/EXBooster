import fs from "node:fs";
import path from "node:path";

const viPath = path.resolve("src/i18n/vi.json");
const enPath = path.resolve("src/i18n/en.json");

const vi = JSON.parse(fs.readFileSync(viPath, "utf8"));
const en = JSON.parse(fs.readFileSync(enPath, "utf8"));

function flattenKeys(obj, prefix = "") {
  const keys = [];
  for (const [k, v] of Object.entries(obj)) {
    const full = prefix ? `${prefix}.${k}` : k;
    if (v && typeof v === "object" && !Array.isArray(v)) {
      keys.push(...flattenKeys(v, full));
    } else {
      keys.push(full);
    }
  }
  return keys;
}

const viKeys = new Set(flattenKeys(vi));
const enKeys = new Set(flattenKeys(en));

const missingInEn = [...viKeys].filter((k) => !enKeys.has(k));
const missingInVi = [...enKeys].filter((k) => !viKeys.has(k));

if (missingInEn.length > 0 || missingInVi.length > 0) {
  if (missingInEn.length > 0) {
    console.error("Missing in en.json:", missingInEn);
  }
  if (missingInVi.length > 0) {
    console.error("Missing in vi.json:", missingInVi);
  }
  process.exit(1);
}

console.log(`i18n check OK: ${viKeys.size} keys match in vi.json and en.json.`);
