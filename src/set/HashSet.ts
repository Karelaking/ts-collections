import {
	AbstractSet,
	type TypeValidationOptions,
} from "../abstracts/AbstractSet";
import type { Collection } from "../interfaces/Collection";
import type { Iterator } from "../interfaces/Iterator";
import type { Set as SetInterface } from "../interfaces/Set";
import { getSetNative, type NativeHashSetInstance } from "../native/set";

/**
 * A hash-based set backed by a native NAPI-RS insertion-ordered table.
 *
 * Preserves JavaScript `SameValueZero` element equality and insertion-order
 * iteration with O(1) average `add`, `remove`, and `contains`.
 */
export class HashSet<T> extends AbstractSet<T> implements SetInterface<T> {
	private readonly native: NativeHashSetInstance<T>;

	constructor(options?: TypeValidationOptions<T>) {
		super(options);
		const { NativeHashSet } = getSetNative();
		this.native = new NativeHashSet<T>();
	}

	override add(element: T): boolean {
		if (
			this.strict &&
			(!this.fastStrict ||
				this.inferredType === undefined ||
				typeof element === "object" ||
				typeof element !== this.inferredType)
		) {
			this.validateElementType(element, () =>
				this.createValidationContext(
					"add",
					"set element",
					element,
					this.native.size()
				)
			);
		}
		return this.native.add(element);
	}

	override remove(element: T): boolean {
		return this.native.remove(element);
	}

	override contains(element: T): boolean {
		return this.native.contains(element);
	}

	override size(): number {
		return this.native.size();
	}

	override clear(): void {
		this.native.clear();
		this.resetTypeInference();
	}

	override iterator(): Iterator<T> {
		const values = this.native.toArray();
		let index = 0;

		return {
			hasNext: () => index < values.length,
			next: () => {
				if (index >= values.length) {
					throw new Error("No more elements");
				}
				const value = values[index++];
				if (value === undefined) {
					throw new Error("Element is undefined");
				}
				return value;
			},
		};
	}

	override toArray(): T[] {
		return this.native.toArray();
	}

	override removeAll(elements: Collection<T> | Iterable<T>): boolean {
		const otherArray = this.toElementArray(elements);
		let modified = false;

		for (const element of otherArray) {
			if (this.native.remove(element)) {
				modified = true;
			}
		}

		return modified;
	}

	override retainAll(elements: Collection<T> | Iterable<T>): boolean {
		const otherSet = new globalThis.Set(this.toElementArray(elements));
		const toRemove: T[] = [];

		for (const element of this.native.toArray()) {
			if (!otherSet.has(element)) {
				toRemove.push(element);
			}
		}

		if (toRemove.length === 0) {
			return false;
		}

		for (const element of toRemove) {
			this.native.remove(element);
		}

		return true;
	}

	private toElementArray(elements: Collection<T> | Iterable<T>): T[] {
		if (this.isCollectionLike(elements)) {
			return (elements as Collection<T>).toArray();
		}

		return Array.from(elements);
	}

	private isCollectionLike(
		elements: Collection<T> | Iterable<T>
	): elements is Collection<T> {
		return typeof (elements as Collection<T>).toArray === "function";
	}
}
