import {
	AbstractSet,
	type TypeValidationOptions,
} from "../abstracts/AbstractSet";
import type { Collection } from "../interfaces/Collection";
import type { Iterator } from "../interfaces/Iterator";
import type { NavigableSet } from "../interfaces/NavigableSet";
import { getSetNative, type NativeTreeSetInstance } from "../native/set";

export interface TreeSetOptions<T> extends TypeValidationOptions<T> {
	comparator?: (a: T, b: T) => number;
}

/**
 * A sorted Set implementation backed by a native NAPI-RS ordered array.
 *
 * Ordering is defined by a custom comparator or by default primitive/date/bigint
 * comparison.
 */
export class TreeSet<T> extends AbstractSet<T> implements NavigableSet<T> {
	private readonly comparator?: (a: T, b: T) => number;
	private readonly native: NativeTreeSetInstance<T>;

	constructor(options?: TreeSetOptions<T>) {
		super(options);
		if (options?.comparator !== undefined) {
			this.comparator = options.comparator;
		}
		const { NativeTreeSet } = getSetNative();
		this.native = new NativeTreeSet<T>(this.comparator);
	}

	override add(element: T): boolean {
		if (this.strict) {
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
		const removed = this.native.remove(element);
		if (removed && this.native.isEmpty()) {
			this.resetTypeInference();
		}
		return removed;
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
		const snapshot = this.native.toArray();
		let index = 0;

		return {
			hasNext: () => index < snapshot.length,
			next: () => {
				if (index >= snapshot.length) {
					throw new Error("No more elements");
				}
				const value = snapshot[index++];
				if (value === undefined) {
					throw new Error("No more elements");
				}
				return value;
			},
		};
	}

	override toArray(): T[] {
		return this.native.toArray();
	}

	first(): T {
		return this.native.first();
	}

	last(): T {
		return this.native.last();
	}

	pollFirst(): T | undefined {
		const value = this.native.pollFirst();
		if (this.native.isEmpty()) {
			this.resetTypeInference();
		}
		return value;
	}

	pollLast(): T | undefined {
		const value = this.native.pollLast();
		if (this.native.isEmpty()) {
			this.resetTypeInference();
		}
		return value;
	}

	lower(element: T): T | undefined {
		return this.native.lower(element);
	}

	floor(element: T): T | undefined {
		return this.native.floor(element);
	}

	ceiling(element: T): T | undefined {
		return this.native.ceiling(element);
	}

	higher(element: T): T | undefined {
		return this.native.higher(element);
	}

	descendingIterator(): Iterator<T> {
		const snapshot = this.native.descendingToArray();
		let index = 0;

		return {
			hasNext: () => index < snapshot.length,
			next: () => {
				if (index >= snapshot.length) {
					throw new Error("No more elements");
				}
				const value = snapshot[index++];
				if (value === undefined) {
					throw new Error("No more elements");
				}
				return value;
			},
		};
	}

	subSet(
		fromElement: T,
		toElement: T,
		fromInclusive = true,
		toInclusive = false
	): TreeSet<T> {
		const result = this.createCompatibleSet();
		for (const value of this.native.subSetValues(
			fromElement,
			toElement,
			fromInclusive,
			toInclusive
		)) {
			result.add(value);
		}
		return result;
	}

	headSet(toElement: T, inclusive = false): TreeSet<T> {
		const result = this.createCompatibleSet();
		for (const value of this.native.headSetValues(toElement, inclusive)) {
			result.add(value);
		}
		return result;
	}

	tailSet(fromElement: T, inclusive = true): TreeSet<T> {
		const result = this.createCompatibleSet();
		for (const value of this.native.tailSetValues(fromElement, inclusive)) {
			result.add(value);
		}
		return result;
	}

	override removeAll(elements: Collection<T> | Iterable<T>): boolean {
		let modified = false;
		const otherValues = this.toElementArray(elements);
		for (const element of otherValues) {
			if (this.remove(element)) {
				modified = true;
			}
		}
		return modified;
	}

	override retainAll(elements: Collection<T> | Iterable<T>): boolean {
		const keepValues = this.toElementArray(elements);
		const modified = this.native.retainValues(keepValues);
		if (modified && this.native.isEmpty()) {
			this.resetTypeInference();
		}
		return modified;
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

	private createCompatibleSet(): TreeSet<T> {
		const options: TreeSetOptions<T> = {
			strict: this.strict,
		};

		if (this.comparator !== undefined) {
			options.comparator = this.comparator;
		}
		if (this.schema !== undefined) {
			options.schema = this.schema;
		}
		if (this.typeValidator !== undefined) {
			options.validator = this.typeValidator;
		}

		return new TreeSet<T>(options);
	}
}
