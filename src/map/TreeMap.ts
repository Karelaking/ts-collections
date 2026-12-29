import {
	AbstractMap,
	type MapTypeValidationOptions,
} from "../abstracts/AbstractMap";
import type { Collection } from "../interfaces/Collection";
import type { Iterator } from "../interfaces/Iterator";
import type { NavigableMap } from "../interfaces/NavigableMap";
import { getMapNative, type NativeTreeMapInstance } from "../native/map";
import { formatValidationContextValue } from "../utils/validation";

export interface TreeMapOptions<K, V> extends MapTypeValidationOptions<K, V> {
	comparator?: (a: K, b: K) => number;
}

/**
 * A sorted Map implementation backed by a native NAPI-RS ordered table.
 *
 * Ordering is determined by a provided comparator or by default key comparison
 * for primitive/date/bigint key types.
 */
export class TreeMap<K, V>
	extends AbstractMap<K, V>
	implements NavigableMap<K, V>
{
	private readonly comparator?: (a: K, b: K) => number;
	private readonly native: NativeTreeMapInstance<K, V>;

	constructor(options?: TreeMapOptions<K, V>) {
		super(options);
		if (options?.comparator !== undefined) {
			this.comparator = options.comparator;
		}
		const { NativeTreeMap } = getMapNative();
		this.native = new NativeTreeMap<K, V>(this.comparator);
	}

	override size(): number {
		return this.native.size();
	}

	override isEmpty(): boolean {
		return this.native.isEmpty();
	}

	override containsKey(key: K): boolean {
		return this.native.containsKey(key);
	}

	override containsValue(value: V): boolean {
		return this.native.containsValue(value);
	}

	override get(key: K): V | undefined {
		return this.native.get(key);
	}

	override put(key: K, value: V): V | undefined {
		if (this.strict) {
			if (
				!this.fastStrictKey ||
				this.inferredKeyType === undefined ||
				typeof key === "object" ||
				typeof key !== this.inferredKeyType
			) {
				this.validateKeyType(key, () =>
					this.createValidationContext(
						"put",
						`key ${formatValidationContextValue(key)}`,
						key,
						this.native.size()
					)
				);
			}
			if (
				!this.fastStrictValue ||
				this.inferredValueType === undefined ||
				typeof value === "object" ||
				typeof value !== this.inferredValueType
			) {
				this.validateValueType(value, () =>
					this.createValidationContext(
						"put",
						`value for key ${formatValidationContextValue(key)}`,
						value,
						this.native.size()
					)
				);
			}
		}
		return this.native.put(key, value);
	}

	override remove(key: K): V | undefined {
		const removed = this.native.remove(key);
		if (this.native.isEmpty()) {
			this.resetTypeInference();
		}
		return removed;
	}

	override clear(): void {
		this.native.clear();
		this.resetTypeInference();
	}

	override keyIterator(): Iterator<K> {
		const keys = this.native.keys();
		let index = 0;

		return {
			hasNext: () => index < keys.length,
			next: () => {
				if (index >= keys.length) {
					throw new Error("No more elements");
				}
				const key = keys[index++];
				if (key === undefined) {
					throw new Error("No more elements");
				}
				return key;
			},
		};
	}

	override valueIterator(): Iterator<V> {
		const values = this.native.values();
		let index = 0;

		return {
			hasNext: () => index < values.length,
			next: () => {
				if (index >= values.length) {
					throw new Error("No more elements");
				}
				const value = values[index++];
				if (value === undefined) {
					throw new Error("No more elements");
				}
				return value;
			},
		};
	}

	override values(): Collection<V> {
		const valueArray = this.native.values();

		return {
			size: () => valueArray.length,
			get length() {
				return valueArray.length;
			},
			isEmpty: () => valueArray.length === 0,
			contains: (value: V) => valueArray.includes(value),
			add: () => {
				throw new Error("Unsupported operation");
			},
			remove: () => {
				throw new Error("Unsupported operation");
			},
			clear: () => {
				throw new Error("Unsupported operation");
			},
			iterator: () => {
				let index = 0;
				return {
					hasNext: () => index < valueArray.length,
					next: () => {
						if (index >= valueArray.length) {
							throw new Error("No more elements");
						}
						const value = valueArray[index++];
						if (value === undefined) {
							throw new Error("No more elements");
						}
						return value;
					},
				};
			},
			toArray: () => [...valueArray],
			containsAll: (other) =>
				other.toArray().every((value) => valueArray.includes(value)),
			addAll: () => {
				throw new Error("Unsupported operation");
			},
			removeAll: () => {
				throw new Error("Unsupported operation");
			},
			retainAll: () => {
				throw new Error("Unsupported operation");
			},
		};
	}

	override keys(): K[] {
		return this.native.keys();
	}

	override entries(): [K, V][] {
		return this.native.entries();
	}

	firstKey(): K {
		return this.native.firstKey();
	}

	lastKey(): K {
		return this.native.lastKey();
	}

	firstEntry(): [K, V] {
		return this.native.firstEntry();
	}

	lastEntry(): [K, V] {
		return this.native.lastEntry();
	}

	pollFirstEntry(): [K, V] | undefined {
		const removed = this.native.pollFirstEntry();
		if (this.native.isEmpty()) {
			this.resetTypeInference();
		}
		return removed;
	}

	pollLastEntry(): [K, V] | undefined {
		const removed = this.native.pollLastEntry();
		if (this.native.isEmpty()) {
			this.resetTypeInference();
		}
		return removed;
	}

	lowerKey(key: K): K | undefined {
		return this.native.lowerKey(key);
	}

	floorKey(key: K): K | undefined {
		return this.native.floorKey(key);
	}

	ceilingKey(key: K): K | undefined {
		return this.native.ceilingKey(key);
	}

	higherKey(key: K): K | undefined {
		return this.native.higherKey(key);
	}

	subMap(
		fromKey: K,
		toKey: K,
		fromInclusive = true,
		toInclusive = false
	): TreeMap<K, V> {
		const result = this.createCompatibleMap();
		for (const [key, value] of this.native.subMapEntries(
			fromKey,
			toKey,
			fromInclusive,
			toInclusive
		)) {
			result.put(key, value);
		}
		return result;
	}

	headMap(toKey: K, inclusive = false): TreeMap<K, V> {
		const result = this.createCompatibleMap();
		for (const [key, value] of this.native.headMapEntries(toKey, inclusive)) {
			result.put(key, value);
		}
		return result;
	}

	tailMap(fromKey: K, inclusive = true): TreeMap<K, V> {
		const result = this.createCompatibleMap();
		for (const [key, value] of this.native.tailMapEntries(fromKey, inclusive)) {
			result.put(key, value);
		}
		return result;
	}

	private createCompatibleMap(): TreeMap<K, V> {
		const options: TreeMapOptions<K, V> = {
			strict: this.strict,
		};

		if (this.comparator !== undefined) {
			options.comparator = this.comparator;
		}
		if (this.keySchema !== undefined) {
			options.keySchema = this.keySchema;
		}
		if (this.valueSchema !== undefined) {
			options.valueSchema = this.valueSchema;
		}
		if (this.keyValidator !== undefined) {
			options.keyValidator = this.keyValidator;
		}
		if (this.valueValidator !== undefined) {
			options.valueValidator = this.valueValidator;
		}

		return new TreeMap<K, V>(options);
	}
}
