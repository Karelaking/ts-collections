import { loadNativeModule } from "./loader";

export interface NativeHashMapInstance<K, V> {
	put(key: K, value: V): V | undefined;
	get(key: K): V | undefined;
	remove(key: K): V | undefined;
	containsKey(key: K): boolean;
	containsValue(value: V): boolean;
	size(): number;
	isEmpty(): boolean;
	clear(): void;
	keys(): K[];
	values(): V[];
	entries(): [K, V][];
}

export interface NativeTreeMapInstance<K, V>
	extends NativeHashMapInstance<K, V> {
	firstKey(): K;
	lastKey(): K;
	firstEntry(): [K, V];
	lastEntry(): [K, V];
	pollFirstEntry(): [K, V] | undefined;
	pollLastEntry(): [K, V] | undefined;
	lowerKey(key: K): K | undefined;
	floorKey(key: K): K | undefined;
	ceilingKey(key: K): K | undefined;
	higherKey(key: K): K | undefined;
	subMapEntries(
		fromKey: K,
		toKey: K,
		fromInclusive: boolean,
		toInclusive: boolean
	): [K, V][];
	headMapEntries(toKey: K, inclusive: boolean): [K, V][];
	tailMapEntries(fromKey: K, inclusive: boolean): [K, V][];
}

export interface MapNativeBindings {
	NativeHashMap: new <K, V>() => NativeHashMapInstance<K, V>;
	NativeTreeMap: new <K, V>(
		comparator?: ((a: K, b: K) => number) | undefined
	) => NativeTreeMapInstance<K, V>;
}

let bindings: MapNativeBindings | undefined;

export function getMapNative(): MapNativeBindings {
	if (!bindings) {
		bindings = loadNativeModule<MapNativeBindings>("map");
	}
	return bindings;
}
