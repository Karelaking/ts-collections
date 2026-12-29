import { execFileSync } from "node:child_process";
import { describe, expect, it } from "vitest";
import {
	ArrayList,
	HashMap,
	HashSet,
	LinkedDeque,
	LinkedList,
	LinkedQueue,
	LinkedStack,
	PriorityQueue,
	TreeMap,
	TreeSet,
} from "../../src/index";
import { resolveNativeModulePath } from "../../src/native/loader";

const MODULES = ["list", "map", "set", "queue", "stack"] as const;

describe("Modular NAPI-RS native addons", () => {
	it("resolves an independent .node binary for every collection module", () => {
		const paths = MODULES.map((mod) => resolveNativeModulePath(mod));
		for (const p of paths) {
			expect(p).toBeDefined();
			expect(p).toMatch(/ts-collections-(list|map|set|queue|stack)\..+\.node$/);
		}
		// Ensure all 5 paths are distinct binaries.
		expect(new Set(paths).size).toBe(MODULES.length);
	});

	it("supports loading a single module without pulling in sibling native addons", () => {
		const probeScript = `
			const listPath = ${JSON.stringify(resolveNativeModulePath("list"))};
			const mod = require(listPath);
			const list = new mod.NativeArrayList();
			list.add(42);
			const loaded = Object.keys(require.cache).filter((k) => k.endsWith(".node"));
			process.stdout.write(JSON.stringify({ size: list.size(), loaded }));
		`;
		const output = execFileSync(process.execPath, ["-e", probeScript], {
			encoding: "utf8",
		});
		const parsed = JSON.parse(output) as { size: number; loaded: string[] };
		expect(parsed.size).toBe(1);
		expect(parsed.loaded).toHaveLength(1);
		expect(parsed.loaded[0]).toContain("ts-collections-list");
	});

	it("preserves BigInt, Date, Symbol, NaN, -0, frozen object, and UTF-16 semantics", () => {
		const map = new HashMap<unknown, unknown>({ strict: false });
		const frozen = Object.freeze({ id: 7 });
		const sym = Symbol.for("ts-collections-native-test");
		const big = 90071992547409931234567890n;

		map.put(frozen, "frozen");
		map.put(sym, "symbol");
		map.put(big, "bigint");
		map.put(Number.NaN, "nan");
		map.put(-0, "zero");

		expect(map.get(frozen)).toBe("frozen");
		expect(map.get({ id: 7 })).toBeUndefined();
		expect(map.get(sym)).toBe("symbol");
		expect(map.get(big)).toBe("bigint");
		expect(map.get(Number.NaN)).toBe("nan");
		expect(map.get(0)).toBe("zero");

		const set = new HashSet<unknown>({ strict: false });
		expect(set.add(big)).toBe(true);
		expect(set.add(big)).toBe(false);
		expect(set.add(Number.NaN)).toBe(true);
		expect(set.add(Number.NaN)).toBe(false);
		expect(set.add(frozen)).toBe(true);
		expect(set.add(frozen)).toBe(false);
		expect(set.contains(frozen)).toBe(true);
		expect(set.contains(sym)).toBe(false);

		const treeSet = new TreeSet<bigint>({ strict: false });
		treeSet.add(10n);
		treeSet.add(-5n);
		treeSet.add(2n);
		treeSet.add(0n);
		expect(treeSet.toArray()).toEqual([-5n, 0n, 2n, 10n]);

		const dateMap = new TreeMap<Date, string>({ strict: false });
		const d1 = new Date("2020-01-01T00:00:00Z");
		const d2 = new Date("2025-01-01T00:00:00Z");
		dateMap.put(d2, "later");
		dateMap.put(d1, "earlier");
		expect(dateMap.firstKey()).toBe(d1);
		expect(dateMap.lastKey()).toBe(d2);

		// UTF-16 code unit ordering: U+E000 (0xE000) > U+1F600 (lead surrogate 0xD83D)
		const utf16Set = new TreeSet<string>();
		utf16Set.add("\uE000");
		utf16Set.add("\u{1F600}");
		expect(utf16Set.toArray()).toEqual(["\u{1F600}", "\uE000"]);
	});

	it("propagates JS comparator errors and rolls back failed PriorityQueue offer", () => {
		const pq = new PriorityQueue<number>({
			comparator: (a, b) => {
				if (a === 999 || b === 999) {
					throw new RangeError("boom");
				}
				return a - b;
			},
		});
		pq.offer(1);
		expect(() => pq.offer(999)).toThrow(RangeError);
		expect(pq.size()).toBe(1);
		expect(pq.peek()).toBe(1);
	});

	it("instantiates all 10 collections cleanly through their native modules", () => {
		expect(new ArrayList().size()).toBe(0);
		expect(new LinkedList().size()).toBe(0);
		expect(new HashMap().size()).toBe(0);
		expect(new TreeMap().size()).toBe(0);
		expect(new HashSet().size()).toBe(0);
		expect(new TreeSet().size()).toBe(0);
		expect(new LinkedQueue().size()).toBe(0);
		expect(new LinkedDeque().size()).toBe(0);
		expect(new PriorityQueue().size()).toBe(0);
		expect(new LinkedStack().size()).toBe(0);
	});
});
