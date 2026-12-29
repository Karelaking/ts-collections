/* global __dirname, __filename */
import { existsSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

export type NativeModuleName =
	| "list"
	| "map"
	| "set"
	| "queue"
	| "stack"
	| "utils";

const moduleCache = new Map<NativeModuleName, unknown>();

function getBaseDir(): string {
	if (typeof __dirname === "string") {
		return __dirname;
	}
	return dirname(fileURLToPath(import.meta.url));
}

function getModuleRequire(): ReturnType<typeof createRequire> {
	if (typeof __filename === "string") {
		return createRequire(__filename);
	}
	return createRequire(import.meta.url);
}

function getTargetSuffix(): string {
	return `${process.platform}-${process.arch}`;
}

function getCandidatePaths(moduleName: NativeModuleName): string[] {
	const baseDir = getBaseDir();
	const targetFile = `ts-collections-${moduleName}.${getTargetSuffix()}.node`;
	const plainFile = `ts-collections-${moduleName}.node`;

	return [
		resolve(baseDir, "../../native", moduleName, targetFile),
		resolve(baseDir, "../../native", moduleName, plainFile),
		resolve(baseDir, "../native", moduleName, targetFile),
		resolve(baseDir, "../native", moduleName, plainFile),
		resolve(process.cwd(), "native", moduleName, targetFile),
		resolve(process.cwd(), "native", moduleName, plainFile),
	];
}

/**
 * Loads a single modular NAPI-RS native addon on demand.
 * Each collection domain (`list`, `map`, `set`, `queue`, `stack`) has its own
 * independent `.node` binary so callers only load the modules they import.
 */
export function loadNativeModule<T>(moduleName: NativeModuleName): T {
	const cached = moduleCache.get(moduleName);
	if (cached !== undefined) {
		return cached as T;
	}

	const candidates = getCandidatePaths(moduleName);
	const resolvedPath = candidates.find((candidate) => existsSync(candidate));
	if (!resolvedPath) {
		throw new Error(
			`Native module "${moduleName}" not found for ${getTargetSuffix()}. ` +
				`Checked:\n${candidates.map((c) => `  - ${c}`).join("\n")}\n` +
				`Run "pnpm build:native" to compile modular NAPI-RS addons.`
		);
	}

	const requireFn = getModuleRequire();
	const loaded = requireFn(resolvedPath) as T;
	moduleCache.set(moduleName, loaded);
	return loaded;
}

/**
 * Resolves the loaded filesystem path of a modular native addon if present.
 */
export function resolveNativeModulePath(
	moduleName: NativeModuleName
): string | undefined {
	return getCandidatePaths(moduleName).find((candidate) =>
		existsSync(candidate)
	);
}
