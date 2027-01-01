import { execFileSync } from "node:child_process";
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";

/**
 * Writes the licences of everything in the helper and the interface, or in the window, for the people who download them.
 * Fails when a library has no licence, or one that is not accepted.
 *
 * Usage: node scripts/writeNotices.mjs helper|window <folder>
 *
 * The helper needs a built interface, because Vite lists the packages that are in it.
 */

const parts = {
  helper: { manifest: "crates/jdesk/Cargo.toml", target: "x86_64-unknown-linux-gnu", hasInterface: true },
  window: { manifest: "desktop/Cargo.toml", target: "x86_64-pc-windows-msvc", hasInterface: false },
};
const interfacePackages = "ui/.svelte-kit/output/client/.vite/licenses.json";
/** What a package in the interface may say its licence is, with the one that counts. `about.toml` has those of the crates. */
const acceptedInInterface = {
  "BSD-3-Clause": "BSD-3-Clause",
  MIT: "MIT",
  "OFL-1.1": "OFL-1.1",
  "(MPL-2.0 OR Apache-2.0)": "Apache-2.0",
};
/** The crates that come without their licence, with its text from their repo. */
const textsFromRepos = {
  "alloc-stdlib": "alloc-stdlib.txt",
  "ts-rs": "ts-rs.txt",
  "ts-rs-macros": "ts-rs.txt",
  "webview2-com": "webview2-rs.txt",
  "webview2-com-macros": "webview2-rs.txt",
  "webview2-com-sys": "webview2-rs.txt",
};
const tools = path.resolve("build/tools");
const licenceFile = /^licen[cs]e|^copying/i;
const extraFile = /^notice|^copyright|third[-_ ]party/i;

function fail(message) {
  console.error(message);
  process.exit(1);
}

function readFiles(folder, pattern) {
  const names = readdirSync(folder, { withFileTypes: true }).filter(entry => entry.isFile() && pattern.test(entry.name));
  return names.map(entry => readFileSync(path.join(folder, entry.name), "utf-8"));
}

/** A library has a name, a version, its licences, the address of its source and the texts that go with it. */
function readCrates({ manifest, target }) {
  const install = ["install", "--quiet", "--root", tools, "cargo-about", "--version", "0.9.3", "--locked", "--features", "cli"];
  execFileSync("cargo", install, { stdio: "inherit" });
  const generate = ["generate", "--locked", "--fail", "--format", "json", "--config", "packaging/notices/about.toml", "--target", target, "--manifest-path", manifest];
  const output = execFileSync(path.join(tools, "bin/cargo-about"), generate, { encoding: "utf-8", maxBuffer: 2 ** 28, stdio: ["ignore", "pipe", "inherit"] });
  const found = JSON.parse(output);

  const libraries = new Map();
  for (const { package: crate } of found.crates) {
    const source = `https://crates.io/crates/${crate.name}/${crate.version}`;
    const folder = path.dirname(crate.manifest_path);
    libraries.set(`${crate.name} ${crate.version}`, { name: crate.name, version: crate.version, licences: [], source, folder, texts: readFiles(folder, extraFile) });
  }
  for (const licence of found.licenses) {
    for (const { crate } of licence.used_by) {
      const library = libraries.get(`${crate.name} ${crate.version}`);
      if (!library.licences.includes(licence.id)) library.licences.push(licence.id);
      if (licence.source_path) library.texts.push(licence.text);
      else library.texts.push(...textsWithoutMatch(library, licence));
    }
  }
  return [...libraries.values()];
}

/** The licence texts of a crate in which cargo-about knew no file. Its own answer is then the standard text, which names nobody. */
function textsWithoutMatch(library, licence) {
  const texts = readFiles(library.folder, licenceFile);
  if (texts.length > 0) return texts;
  const fromRepo = textsFromRepos[library.name];
  if (fromRepo) return [readFileSync(path.join("packaging/notices/crates", fromRepo), "utf-8")];
  // Only the text of Apache-2.0 is the same for everyone. The others start with who holds the copyright.
  if (licence.id === "Apache-2.0") return [licence.text];
  return fail(`${library.name} ${library.version} comes without the text of its licence, ${licence.id}. Add it to packaging/notices/crates.`);
}

/** Finds the folder of a package among those that pnpm has installed. */
function findPackage(name, version) {
  const store = "node_modules/.pnpm";
  const start = `${name.replace("/", "+")}@${version}`;
  const entry = readdirSync(store).find(folder => folder === start || folder.startsWith(`${start}_`));
  if (!entry) fail(`${name} ${version} is in the interface, and pnpm has not installed it.`);
  return path.join(store, entry, "node_modules", name);
}

function readInterfacePackages() {
  const packages = JSON.parse(readFileSync(interfacePackages, "utf-8"));
  // Vite lists the packages of the main interface, but leaves out the ones in workers.
  const { name, version, license } = JSON.parse(readFileSync("ui/node_modules/highlight.js/package.json", "utf-8"));
  return [...packages, { name, version, identifier: license }].map(({ name, version, identifier }) => {
    const licence = acceptedInInterface[identifier];
    if (!licence) fail(`${name} ${version} has the licence ${identifier}, which is not accepted.`);
    const folder = findPackage(name, version);
    const texts = readFiles(folder, licenceFile);
    if (texts.length === 0) fail(`${name} ${version} comes without a licence text.`);
    texts.push(...readFiles(folder, extraFile));
    return { name, version, licences: [licence], source: `https://www.npmjs.com/package/${name}/v/${version}`, texts };
  });
}

/** What no list of packages has, such as a C library inside a crate. The first line of each file is its title. */
function readOthers(part) {
  const folder = `packaging/notices/${part}`;
  return readdirSync(folder).map(name => readFileSync(path.join(folder, name), "utf-8").trim());
}

function describe(libraries, others) {
  const counts = new Map();
  const namesByText = new Map();
  for (const { name, version, licences, texts } of libraries) {
    for (const licence of licences) counts.set(licence, (counts.get(licence) ?? 0) + 1);
    for (const text of new Set(texts.map(text => text.replaceAll("\r\n", "\n").trim()))) {
      namesByText.set(text, [...(namesByText.get(text) ?? []), `${name} ${version}`]);
    }
  }
  const byCount = [...counts].sort(([, first], [, second]) => second - first);
  const line = "=".repeat(80);
  return [
    "THIRD-PARTY NOTICES",
    "jdesk has the work of others in it. This file lists each part with its licence, the address of its source, and then the texts. RUST-LIBRARY-NOTICES.html has those of Rust's standard library.",
    "A part under MPL-2.0 is used as it was published. Its source is at its address, under the same licence.",
    byCount.map(([licence, count]) => `${String(count).padStart(5)}  ${licence}`).join("\n"),
    libraries.map(({ name, version, licences, source }) => `${name} ${version} (${licences.join(" and ")}) ${source}`).join("\n"),
    ...others.map(text => `${line}\n${text}`),
    ...[...namesByText].map(([text, names]) => `${line}\n${names.join(", ")}\n\n${text}`),
  ].join("\n\n");
}

const [part, folder] = process.argv.slice(2);
const chosen = parts[part];
if (!chosen || !folder) fail("Usage: node scripts/writeNotices.mjs helper|window <folder>");

const libraries = readCrates(chosen);
if (chosen.hasInterface) libraries.push(...readInterfacePackages());
const unlicensed = libraries.filter(({ licences, texts }) => licences.length === 0 || texts.length === 0);
if (unlicensed.length > 0) fail(`No licence was found for ${unlicensed.map(({ name }) => name).join(", ")}.`);

mkdirSync(folder, { recursive: true });
writeFileSync(path.join(folder, "THIRD-PARTY-NOTICES.txt"), `${describe(libraries, readOthers(part))}\n`);
const toolchain = execFileSync("rustc", ["--print", "sysroot"], { encoding: "utf-8" }).trim();
writeFileSync(path.join(folder, "RUST-LIBRARY-NOTICES.html"), readFileSync(path.join(toolchain, "share/doc/rust/COPYRIGHT-library.html")));
console.warn(`Wrote the notices of ${libraries.length} libraries to ${folder}`);
