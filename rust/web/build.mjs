// Builds the browser sandbox into a static folder: node web/build.mjs [output folder]
// Needs the wasm32-unknown-unknown target and the wasm-bindgen CLI version from Cargo.lock.
// Set WASM_OPT to the path of binaryen's wasm-opt for a smaller download.
import { execFileSync } from "node:child_process";
import { copyFileSync, cpSync, mkdirSync, readFileSync, readdirSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { homedir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const web = dirname(fileURLToPath(import.meta.url));
const root = dirname(web);
const out = resolve(process.argv[2] ?? join(web, "dist"));
const run = (cmd, args, env = {}) =>
  execFileSync(cmd, args, { cwd: root, stdio: ["ignore", "pipe", "inherit"], maxBuffer: 1 << 28, env: { ...process.env, ...env } });

// Panic messages carry source paths, which must not name the person who built this.
const home = homedir();
run("cargo", ["rustc", "--lib", "--crate-type", "cdylib", "--profile", "web", "--target", "wasm32-unknown-unknown"], {
  CARGO_ENCODED_RUSTFLAGS: [`--remap-path-prefix=${home}=/home`, `--remap-path-prefix=${root}=/tear`].join("\x1f"),
});

const meta = JSON.parse(run("cargo", ["metadata", "--format-version", "1", "--filter-platform", "wasm32-unknown-unknown"]));
const wasm = join(meta.target_directory, "wasm32-unknown-unknown", "web", "tear_app.wasm");
rmSync(out, { recursive: true, force: true });
mkdirSync(join(out, "sounds"), { recursive: true });
run("wasm-bindgen", [wasm, "--target", "web", "--no-typescript", "--remove-name-section", "--out-name", "app", "--out-dir", out]);

const app = join(out, "app_bg.wasm");
if (process.env.WASM_OPT) {
  const opt = process.env.WASM_OPT;
  const args = ["-Os", "--all-features", app, "-o", `${app}.opt`];
  // The npm package ships it as a script for Node.
  const script = readFileSync(opt).subarray(0, 2).toString() === "#!" || opt.endsWith(".js");
  script ? run(process.execPath, [opt, ...args]) : run(opt, args);
  renameSync(`${app}.opt`, app);
}

// Rune embeds a small cut of Inter and fetches the full faces from beside app.js.
const text = meta.packages.find((p) => p.name === "rune-text");
for (const face of ["Regular", "Medium", "SemiBold"]) {
  copyFileSync(join(dirname(text.manifest_path), "assets", "web", `Inter-${face}.ttf`), join(out, `Inter-${face}.ttf`));
}
cpSync(join(root, "assets", "sounds"), join(out, "sounds"), { recursive: true });

const hash = (file) => createHash("sha256").update(readFileSync(join(out, file))).digest("hex").slice(0, 12);
const page = readFileSync(join(web, "index.html"), "utf8")
  .replace("./app.js", `./app.js?v=${hash("app.js")}`)
  .replace("./app_bg.wasm", `./app_bg.wasm?v=${hash("app_bg.wasm")}`);
writeFileSync(join(out, "index.html"), page);

for (const file of readdirSync(out, { recursive: true })) {
  const s = statSync(join(out, file));
  if (s.isFile()) console.log(`${String(s.size).padStart(9)}  ${file}`);
}
