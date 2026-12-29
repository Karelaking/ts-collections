import { defineConfig } from "tsup";

export default defineConfig({
	entry: {
		index: "src/index.ts",
		list: "src/list/index.ts",
		map: "src/map/index.ts",
		set: "src/set/index.ts",
		queue: "src/queue/index.ts",
		stack: "src/stack/index.ts",
		errors: "src/errors/index.ts",
		utils: "src/utils/index.ts",
		interfaces: "src/interfaces/index.ts",
		abstracts: "src/abstracts/index.ts",
	},
	format: ["esm", "cjs"],
	target: "ES2022",
	dts: false,
	clean: true,
	sourcemap: true,
	treeshake: true,
	splitting: true,
	keepNames: true,
	outDir: "dist",
});
