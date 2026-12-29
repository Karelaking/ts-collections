import {
	AbstractMap,
	type MapTypeValidationOptions,
} from "../abstracts/AbstractMap";
import type { Iterator } from "../interfaces/Iterator";
import type { Map as MapInterface } from "../interfaces/Map";
import type { ReadOnlyCollection } from "../interfaces/ReadOnlyCollection";
import { getMapNative, type NativeHashMapInstance } from "../native/map";
import { formatValidationContextValue } from "../utils/validation";

/**
 * A hash-based map backed by a native NAPI-RS insertion-ordered table.
 *
 * Preserves JavaScript `SameValueZero` key equality, strict (`===`) value
 * equality for `containsValue`, and insertion-order iteration with O(1)
 * average lookup, insertion, and removal.
 */
export class HashMap<K, V>
	extends AbstractMap<K, V>
	implements MapInterface<K, V>
{
	private readonly native: NativeHashMapInstance<K, V>;

	constructor(options?: MapTypeValidationOptions<K, V>) {
		super(options);
		const { NativeHashMap } = getMapNative();
		this.native = new NativeHashMap<K, V>();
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

	override get(key: K): V | undefined {
		return this.native.get(key);
	}

	override remove(key: K): V | undefined {
		return this.native.remove(key);
	}

	override containsKey(key: K): boolean {
		return this.native.containsKey(key);
	}

	override containsValue(value: V): boolean {
		return this.native.containsValue(value);
	}

	override size(): number {
		return this.native.size();
	}

	override isEmpty(): boolean {
		return this.native.isEmpty();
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

	override values(): ReadOnlyCollection<V> {
		const valueArray = this.native.values();
		return {
			size: () => valueArray.length,
			get length() {
				return valueArray.length;
			},
			isEmpty: () => valueArray.length === 0,
			contains: (v: V) => valueArray.includes(v),
			iterator: () => {
				let idx = 0;
				return {
					hasNext: () => idx < valueArray.length,
					next: () => {
						if (idx >= valueArray.length) {
							throw new Error("No more elements");
						}
						const value = valueArray[idx++];
						if (value === undefined) {
							throw new Error("Value is undefined");
						}
						return value;
					},
				};
			},
			toArray: () => [...valueArray],
			containsAll: (other) => {
				return other.toArray().every((v) => valueArray.includes(v));
			},
		};
	}

	override keys(): K[] {
		return this.native.keys();
	}

	override entries(): [K, V][] {
		return this.native.entries();
	}
}
