#!/usr/bin/env node
/**
 * Builds one or more modular NAPI-RS native addons from the Cargo workspace
 * and copies each `.node` binary into `native/<module>/`.
 *
 * Usage:
 *   node scripts/build-native.mjs              # build all modules
 *   node scripts/build-native.mjs list map     # build only list and map
 */

import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, statSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ALL_MODULES = ["list", "map", "set", "queue", "stack", "utils"];

const rootDir = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const manifestPath = join(rootDir, "crates", "Cargo.toml");
const targetDir = process.env.CARGO_TARGET_DIR
	? resolve(process.env.CARGO_TARGET_DIR)
	: join(rootDir, "crates", "target");

const requested = process.argv.slice(2);
const modules = requested.length > 0 ? requested : ALL_MODULES;

for (const mod of modules) {
	if (!ALL_MODULES.includes(mod)) {
		console.error(
			`Unknown native module "${mod}". Valid modules: ${ALL_MODULES.join(", ")}`
		);
		process.exit(1);
	}
}

function getSharedLibFilename(moduleName) {
	const crateLib = `ts_collections_${moduleName}`;
	if (process.platform === "win32") {
		return `${crateLib}.dll`;
	}
	if (process.platform === "darwin") {
		return `lib${crateLib}.dylib`;
	}
	return `lib${crateLib}.so`;
}

const cargoArgs = ["build", "--release", "--manifest-path", manifestPath];
for (const mod of modules) {
	cargoArgs.push("-p", `ts-collections-${mod}`);
}

console.log(`Building native modules: ${modules.join(", ")}`);
execFileSync("cargo", cargoArgs, {
	cwd: rootDir,
	stdio: "inherit",
	env: {
		...process.env,
		CARGO_TARGET_DIR: targetDir,
	},
});

const suffix = `${process.platform}-${process.arch}`;

for (const mod of modules) {
	const libPath = join(targetDir, "release", getSharedLibFilename(mod));
	if (!existsSync(libPath)) {
		console.error(`Expected compiled library not found: ${libPath}`);
		process.exit(1);
	}
	const outDir = join(rootDir, "native", mod);
	mkdirSync(outDir, { recursive: true });
	const outFile = join(outDir, `ts-collections-${mod}.${suffix}.node`);
	copyFileSync(libPath, outFile);
	const sizeKb = (statSync(outFile).size / 1024).toFixed(1);
	console.log(`  ✓ native/${mod}/ts-collections-${mod}.${suffix}.node (${sizeKb} KiB)`);
}
