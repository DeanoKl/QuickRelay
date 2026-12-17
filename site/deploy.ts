import { build } from "vite";

/**
 * Builds the site and reports what happened: how many files were written, or why it failed.
 *
 * Run it with no arguments from a WebView-free Node runtime, as `npm run build:deploy`. The site is a
 * plain static page, so this needs no Rust, no Tauri, and no Windows-only tooling.
 */
try {
  const result = await build({ logLevel: "warn" });
  const outputs = Array.isArray(result) ? result : [result];
  const files = outputs.flatMap((r) => ("output" in r ? r.output : []));
  const written = files.filter((f) => f.type === "asset" || f.type === "chunk");
  console.log(`Site built: ${written.length} files in dist/`);
} catch (error) {
  console.error(`Site build failed: ${error instanceof Error ? error.message : String(error)}`);
  console.error("Run `npm install` inside site/ first, then try again.");
  process.exitCode = 1;
}
