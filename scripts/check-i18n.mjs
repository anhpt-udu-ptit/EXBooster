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

let hasError = false;

if (missingInEn.length > 0 || missingInVi.length > 0) {
  if (missingInEn.length > 0) {
    console.error("Missing in en.json:", missingInEn);
  }
  if (missingInVi.length > 0) {
    console.error("Missing in vi.json:", missingInVi);
  }
  hasError = true;
}

// Verify 100% of Rust tweak IDs have full hover metadata in both vi.json and en.json
const tweaksDir = path.resolve("crates/exbooster-core/src/tweaks");
const rustTweakIds = new Set();
for (const file of fs.readdirSync(tweaksDir)) {
  if (!file.endsWith(".rs")) continue;
  const content = fs.readFileSync(path.join(tweaksDir, file), "utf8");
  const matches = content.matchAll(/id:\s*"([a-z0-9_]+\.[a-z0-9_]+)"/g);
  for (const m of matches) {
    rustTweakIds.add(m[1]);
  }
}

const requiredFields = ["name", "desc", "mechanism", "pros", "cons", "impact", "rollback"];
for (const id of [...rustTweakIds].sort()) {
  for (const [lang, root] of [["vi.json", vi], ["en.json", en]]) {
    const entry = root.tweak?.[id];
    if (!entry) {
      console.error(`Missing tweak.${id} in ${lang}`);
      hasError = true;
      continue;
    }
    for (const field of requiredFields) {
      const val = entry[field];
      if (field === "pros" || field === "cons") {
        if (!Array.isArray(val) || val.length === 0) {
          console.error(`tweak.${id}.${field} must be a non-empty array in ${lang}`);
          hasError = true;
        }
      } else if (typeof val !== "string" || val.trim().length === 0) {
        console.error(`tweak.${id}.${field} must be a non-empty string in ${lang}`);
        hasError = true;
      }
    }
  }
}

// Enforce 0% Unicode emoji across src/
const emojiRe = /\p{Extended_Pictographic}/u;
function scanEmojis(dir) {
  for (const item of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, item.name);
    if (item.isDirectory()) {
      scanEmojis(full);
    } else if (/\.(ts|tsx|json|css|html)$/.test(item.name)) {
      const text = fs.readFileSync(full, "utf8");
      const match = text.match(emojiRe);
      if (match) {
        console.error(`Forbidden emoji '${match[0]}' found in ${full}`);
        hasError = true;
      }
    }
  }
}
scanEmojis(path.resolve("src"));

if (hasError) {
  process.exit(1);
}

console.log(
  `i18n check OK: ${viKeys.size} keys match, ${rustTweakIds.size}/${rustTweakIds.size} tweaks have full hover metadata (VI/EN), 0 emojis in src/.`
);
