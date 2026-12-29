#!/usr/bin/env node
/**
 * Bumps package + Cargo workspace versions, builds all modular NAPI-RS native
 * addons and JS/DTS bundles, runs tests, commits & tags the release, and
 * publishes to the npm registry via `pnpm publish`.
 *
 * Usage:
 *   node scripts/release.mjs patch
 *   node scripts/release.mjs minor --dry-run
 *   node scripts/release.mjs major --tag latest
 *   node scripts/release.mjs 1.2.0 --otp 123456
 *   node scripts/release.mjs prerelease --tag beta
 *
 * Flags:
 *   --dry-run       Build, test, and preview package without committing/pushing/publishing
 *   --skip-tests    Skip running the Vitest suite
 *   --no-push       Skip `git push` and `git push --tags`
 *   --allow-dirty   Allow uncommitted non-whitespace changes
 *   --tag <tag>     npm dist-tag (default: "latest")
 *   --otp <code>    npm 2FA one-time password
 *   -h, --help      Show this help text
 */

import { execFileSync, spawnSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const SEMVER_RE =
	/^(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?(?:\+([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?$/;

const BUMP_TYPES = new Set([
	"patch",
	"minor",
	"major",
	"prepatch",
	"preminor",
	"premajor",
	"prerelease",
]);

const rootDir = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const packageJsonPath = join(rootDir, "package.json");
const cargoTomlPath = join(rootDir, "crates", "Cargo.toml");

function printHelp() {
	console.log(`Usage: node scripts/release.mjs <bump|version> [flags]

Bump types:
  patch | minor | major | prepatch | preminor | premajor | prerelease | <x.y.z>

Flags:
  --dry-run       Run build, tests, and pack preview without mutating git or publishing
  --skip-tests    Skip Vitest verification
  --no-push       Commit and tag locally without pushing to origin
  --allow-dirty   Ignore uncommitted non-whitespace changes
  --tag <name>    npm dist-tag (default: latest)
  --otp <code>    npm 2FA one-time password
  -h, --help      Show help
`);
}

function parseArgs(argv) {
	let target = null;
	const flags = {
		dryRun: false,
		skipTests: false,
		noPush: false,
		allowDirty: false,
		tag: "latest",
		otp: null,
	};

	for (let i = 0; i < argv.length; i++) {
		const arg = argv[i];
		if (arg === "-h" || arg === "--help") {
			printHelp();
			process.exit(0);
		}
		if (arg === "--dry-run") {
			flags.dryRun = true;
		} else if (arg === "--skip-tests") {
			flags.skipTests = true;
		} else if (arg === "--no-push") {
			flags.noPush = true;
		} else if (arg === "--allow-dirty") {
			flags.allowDirty = true;
		} else if (arg === "--tag") {
			const val = argv[++i];
			if (!val) {
				throw new Error("Missing value for --tag");
			}
			flags.tag = val;
		} else if (arg === "--otp") {
			const val = argv[++i];
			if (!val) {
				throw new Error("Missing value for --otp");
			}
			flags.otp = val;
		} else if (arg.startsWith("-")) {
			throw new Error(`Unknown flag: ${arg}`);
		} else if (target === null) {
			target = arg;
		} else {
			throw new Error(`Unexpected extra argument: ${arg}`);
		}
	}

	if (!target) {
		throw new Error("Missing version bump argument (e.g. patch, minor, major, or 1.2.3)");
	}

	return { target, flags };
}

function bumpVersion(current, bump, preid) {
	const match = SEMVER_RE.exec(current);
	if (!match) {
		throw new Error(`Current package.json version is not valid semver: "${current}"`);
	}

	let major = Number(match[1]);
	let minor = Number(match[2]);
	let patch = Number(match[3]);
	const pre = match[4];

	if (SEMVER_RE.test(bump)) {
		return bump;
	}
	if (!BUMP_TYPES.has(bump)) {
		throw new Error(
			`Invalid bump "${bump}". Expected one of: ${Array.from(BUMP_TYPES).join(", ")} or an explicit semver.`
		);
	}

	const tagId = preid && preid !== "latest" ? preid : "alpha";

	switch (bump) {
		case "major":
			return `${major + 1}.0.0`;
		case "minor":
			return `${major}.${minor + 1}.0`;
		case "patch":
			return pre ? `${major}.${minor}.${patch}` : `${major}.${minor}.${patch + 1}`;
		case "premajor":
			return `${major + 1}.0.0-${tagId}.0`;
		case "preminor":
			return `${major}.${minor + 1}.0-${tagId}.0`;
		case "prepatch":
			return `${major}.${minor}.${patch + 1}-${tagId}.0`;
		case "prerelease": {
			if (!pre) {
				return `${major}.${minor}.${patch + 1}-${tagId}.0`;
			}
			const parts = pre.split(".");
			const last = parts[parts.length - 1];
			if (/^\d+$/.test(last)) {
				parts[parts.length - 1] = String(Number(last) + 1);
				return `${major}.${minor}.${patch}-${parts.join(".")}`;
			}
			return `${major}.${minor}.${patch}-${pre}.0`;
		}
		default:
			throw new Error(`Unsupported bump type: ${bump}`);
	}
}

function run(cmd, args, opts = {}) {
	const isWindows = process.platform === "win32";
	const display = [cmd, ...args].join(" ");
	console.log(`\n$ ${display}`);
	const result = spawnSync(cmd, args, {
		cwd: rootDir,
		stdio: "inherit",
		shell: isWindows && cmd === "pnpm",
		env: { ...process.env, ...opts.env },
	});
	if (result.error) {
		throw result.error;
	}
	if (result.status !== 0) {
		throw new Error(`Command failed (${result.status}): ${display}`);
	}
}

function gitOutput(args) {
	return execFileSync("git", args, {
		cwd: rootDir,
		encoding: "utf8",
	}).trim();
}

function checkGitClean(allowDirty) {
	if (allowDirty) {
		return;
	}
	// Ignore CRLF-only diffs common across Windows/WSL checkouts.
	const diff = gitOutput(["diff", "-w", "--name-only"]);
	const staged = gitOutput(["diff", "--cached", "--name-only"]);
	if (diff || staged) {
		const files = [diff, staged].filter(Boolean).join("\n");
		throw new Error(
			`Working tree has uncommitted changes:\n${files}\nCommit/stash them or pass --allow-dirty.`
		);
	}
}

function updateCargoWorkspaceVersion(originalToml, nextVersion) {
	const updated = originalToml.replace(
		/(\[workspace\.package\][\s\S]*?^version\s*=\s*")([^"]+)(")/m,
		`$1${nextVersion}$3`
	);
	if (updated === originalToml) {
		throw new Error("Could not locate [workspace.package].version in crates/Cargo.toml");
	}
	return updated;
}

function main() {
	const { target, flags } = parseArgs(process.argv.slice(2));

	checkGitClean(flags.allowDirty);

	const originalPkgText = readFileSync(packageJsonPath, "utf8");
	const originalCargoText = readFileSync(cargoTomlPath, "utf8");
	const pkg = JSON.parse(originalPkgText);
	const currentVersion = pkg.version;
	const nextVersion = bumpVersion(currentVersion, target, flags.tag);

	if (nextVersion === currentVersion) {
		throw new Error(`Next version equals current version (${currentVersion})`);
	}

	const tagName = `v${nextVersion}`;
	const existingTag = gitOutput(["tag", "-l", tagName]);
	if (existingTag) {
		throw new Error(`Git tag "${tagName}" already exists`);
	}

	console.log(
		`Releasing ${pkg.name}: ${currentVersion} -> ${nextVersion}` +
			(flags.dryRun ? " (DRY RUN)" : "")
	);

	let committed = false;

	try {
		// 1. Update package.json and crates/Cargo.toml in lockstep.
		const pkgEol = originalPkgText.includes("\r\n") ? "\r\n" : "\n";
		const updatedPkgText = originalPkgText.replace(
			/("version"\s*:\s*")([^"]+)(")/,
			`$1${nextVersion}$3`
		);
		if (updatedPkgText === originalPkgText) {
			throw new Error("Could not update version field in package.json");
		}
		const updatedCargoText = updateCargoWorkspaceVersion(
			originalCargoText,
			nextVersion
		);
		writeFileSync(packageJsonPath, updatedPkgText, "utf8");
		writeFileSync(cargoTomlPath, updatedCargoText, "utf8");
		console.log(`Updated package.json and crates/Cargo.toml to ${nextVersion}${pkgEol === "\r\n" ? "" : ""}`);

		// 2. Build all modular native NAPI-RS addons and JS/DTS bundles.
		run("pnpm", ["build:native"]);
		run("pnpm", ["build:js"]);

		// 3. Run full test suite.
		if (!flags.skipTests) {
			run("pnpm", ["test"], { env: { CI: "1" } });
		}

		// 4. Verify the tarball contents before publishing.
		run("pnpm", ["pack", "--dry-run"]);

		if (flags.dryRun) {
			console.log(`\nDry run complete for ${pkg.name}@${nextVersion}. Reverting version files.`);
			return;
		}

		// 5. Commit and tag the release.
		run("git", ["add", "package.json", "crates/Cargo.toml"]);
		run("git", ["commit", "--no-verify", "-m", `chore(release): ${tagName}`]);
		run("git", ["tag", "-a", tagName, "-m", `Release ${tagName}`]);
		committed = true;

		// 6. Publish to npmjs via pnpm.
		const publishArgs = [
			"publish",
			"--access",
			"public",
			"--no-git-checks",
			"--tag",
			flags.tag,
		];
		if (flags.otp) {
			publishArgs.push("--otp", flags.otp);
		}
		run("pnpm", publishArgs);

		// 7. Push release commit and tag.
		if (!flags.noPush) {
			run("git", ["push"]);
			run("git", ["push", "origin", tagName]);
		}

		console.log(`\nPublished ${pkg.name}@${nextVersion} (${tagName}) successfully.`);
	} finally {
		if (!committed) {
			writeFileSync(packageJsonPath, originalPkgText, "utf8");
			writeFileSync(cargoTomlPath, originalCargoText, "utf8");
		}
	}
}

try {
	main();
} catch (error) {
	console.error(`\nRelease failed: ${error instanceof Error ? error.message : String(error)}`);
	process.exit(1);
}
