import {
	AbstractList,
	type TypeValidationOptions,
} from "../abstracts/AbstractList";
import type { Iterator } from "../interfaces/Iterator";
import type { List } from "../interfaces/List";
import { getListNative, type NativeListInstance } from "../native/list";

/**
 * A resizable, ordered list backed by a native NAPI-RS `Vec`.
 *
 * This list behaves like Java’s `ArrayList`: it stores elements in insertion
 * order, supports random access by index, and grows as needed when elements
 * are appended or inserted.
 */
export class ArrayList<T> extends AbstractList<T> implements List<T> {
	private readonly native: NativeListInstance<T>;

	constructor(options?: TypeValidationOptions<T>) {
		super(options);
		const { NativeArrayList } = getListNative();
		this.native = new NativeArrayList<T>();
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
					`element at index ${this.native.size()}`,
					element,
					this.native.size()
				)
			);
		}
		return this.native.add(element);
	}

	override addAll(elements: Iterable<T>): boolean {
		if (!this.strict && this.native.addBatch) {
			const batch = Array.isArray(elements) ? elements : Array.from(elements);
			return this.native.addBatch(batch);
		}
		let modified = false;
		for (const element of elements) {
			if (this.strict) {
				this.validateElementType(element, () => {
					const sizeBefore = this.native.size();
					return this.createValidationContext(
						"addAll",
						`element at index ${sizeBefore}`,
						element,
						sizeBefore
					);
				});
			}
			this.native.add(element);
			modified = true;
		}
		return modified;
	}

	override addFirst(element: T): void {
		if (this.strict) {
			this.validateElementType(element, () =>
				this.createValidationContext(
					"addFirst",
					"first element",
					element,
					this.native.size()
				)
			);
		}
		this.native.addFirst(element);
	}

	override addLast(element: T): void {
		if (this.strict) {
			this.validateElementType(element, () => {
				const sizeBefore = this.native.size();
				return this.createValidationContext(
					"addLast",
					`element at index ${sizeBefore}`,
					element,
					sizeBefore
				);
			});
		}
		this.native.addLast(element);
	}

	override get(index: number): T {
		return this.native.get(index);
	}

	override getFirst(): T {
		return this.native.getFirst();
	}

	override getLast(): T {
		return this.native.getLast();
	}

	override set(index: number, element: T): T {
		const sizeBefore = this.native.size();
		if (index < 0 || index >= sizeBefore) {
			throw new Error(`Index out of bounds: ${index}`);
		}
		if (this.strict) {
			this.validateElementType(element, () =>
				this.createValidationContext(
					"set",
					`element at index ${index}`,
					element,
					sizeBefore
				)
			);
		}
		return this.native.set(index, element);
	}

	override addAt(index: number, element: T): void {
		const sizeBefore = this.native.size();
		if (index < 0 || index > sizeBefore) {
			throw new Error(`Index out of bounds: ${index}`);
		}
		if (this.strict) {
			this.validateElementType(element, () =>
				this.createValidationContext(
					"addAt",
					`element at index ${index}`,
					element,
					sizeBefore
				)
			);
		}
		this.native.addAt(index, element);
	}

	override remove(element: T): boolean {
		return this.native.remove(element);
	}

	override removeAt(index: number): T {
		return this.native.removeAt(index);
	}

	override removeFirst(): T {
		return this.native.removeFirst();
	}

	override removeLast(): T {
		return this.native.removeLast();
	}

	override indexOf(element: T): number {
		return this.native.indexOf(element);
	}

	override lastIndexOf(element: T): number {
		return this.native.lastIndexOf(element);
	}

	override subList(fromIndex: number, toIndex: number): List<T> {
		const subArray = this.native.slice(fromIndex, toIndex);
		const subList = new ArrayList<T>();
		for (const element of subArray) {
			subList.add(element);
		}
		return subList;
	}

	override size(): number {
		return this.native.size();
	}

	override clear(): void {
		this.native.clear();
		this.resetTypeInference();
	}

	override contains(element: T): boolean {
		return this.native.contains(element);
	}

	override iterator(): Iterator<T> {
		let index = 0;
		const native = this.native;
		return {
			hasNext: () => index < native.size(),
			next: () => {
				if (index >= native.size()) {
					throw new Error("No more elements");
				}
				const element = native.get(index);
				index += 1;
				if (element === undefined) {
					throw new Error("No more elements");
				}
				return element as T;
			},
		};
	}

	override toArray(): T[] {
		return this.native.toArray();
	}

	override isEmpty(): boolean {
		return this.native.isEmpty();
	}

	override toString(): string {
		return `[${this.native
			.toArray()
			.map((e) => String(e))
			.join(", ")}]`;
	}
}
