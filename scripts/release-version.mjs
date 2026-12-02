import path from "node:path";
import { fileURLToPath } from "node:url";
import { buildVersion, setProjectVersion } from "./release-lib.mjs";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
try {
  const [version, migration, extra] = process.argv.slice(2);
  if (!version || extra || (migration !== undefined && migration !== "--migrate-local")) {
    throw new Error("Usage: node scripts/release-version.mjs X.Y.Z[-beta.N] [--migrate-local]");
  }
  const next = buildVersion(version);
  const current = setProjectVersion(root, next, { migrateLocal: migration === "--migrate-local" });
  const label = next.includes('-beta.') ? 'Internal build' : 'Stable release candidate';
  console.log(`${label}: ${current} -> ${next}. Package, Cargo, and Tauri versions agree.`);
} catch (error) {
  console.error(`release-version: ${error.message}`);
  process.exitCode = 1;
}
