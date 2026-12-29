import {
	AbstractList,
	type TypeValidationOptions,
} from "../abstracts/AbstractList";
import type { Iterator } from "../interfaces/Iterator";
import type { List } from "../interfaces/List";
import { getListNative, type NativeLinkedListInstance } from "../native/list";

/**
 * A doubly linked list backed by a native NAPI-RS arena that supports
 * efficient insertions and removals at both ends.
 *
 * This list behaves like Java's `LinkedList`: it maintains bidirectional node
 * links for forward and reverse traversal, and provides constant-time access
 * to head and tail elements.
 */
export class LinkedList<T> extends AbstractList<T> implements List<T> {
	private readonly native: NativeLinkedListInstance<T>;

	constructor(options?: TypeValidationOptions<T>) {
		super(options);
		const { NativeLinkedList } = getListNative();
		this.native = new NativeLinkedList<T>();
	}

	override add(element: T): boolean {
		if (this.strict) {
			this.validateElementType(element, () => {
				const sizeBefore = this.native.size();
				return this.createValidationContext(
					"add",
					`element at index ${sizeBefore}`,
					element,
					sizeBefore
				);
			});
		}
		this.native.addLast(element);
		return true;
	}

	override addFirst(element: T): void {
		if (this.strict) {
			this.validateElementType(element, () =>
				this.createValidationContext(
					"addFirst",
					"element at the front of the list",
					element,
					this.native.size()
				)
			);
		}
		this.native.addFirst(element);
	}

	override addLast(element: T): void {
		if (this.strict) {
			this.validateElementType(element, () =>
				this.createValidationContext(
					"addLast",
					"element at the end of the list",
					element,
					this.native.size()
				)
			);
		}
		this.native.addLast(element);
	}

	override addAll(elements: Iterable<T>): boolean {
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
			this.native.addLast(element);
			modified = true;
		}
		return modified;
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

	override removeFirst(): T {
		const value = this.native.removeFirst();
		if (this.native.isEmpty()) {
			this.resetTypeInference();
		}
		return value;
	}

	override removeLast(): T {
		const value = this.native.removeLast();
		if (this.native.isEmpty()) {
			this.resetTypeInference();
		}
		return value;
	}

	override remove(element: T): boolean {
		const removed = this.native.remove(element);
		if (removed && this.native.isEmpty()) {
			this.resetTypeInference();
		}
		return removed;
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

	override removeAt(index: number): T {
		const value = this.native.removeAt(index);
		if (this.native.isEmpty()) {
			this.resetTypeInference();
		}
		return value;
	}

	override indexOf(element: T): number {
		return this.native.indexOf(element);
	}

	override lastIndexOf(element: T): number {
		return this.native.lastIndexOf(element);
	}

	override subList(fromIndex: number, toIndex: number): List<T> {
		const values = this.native.slice(fromIndex, toIndex);
		const subList = new LinkedList<T>();
		for (const value of values) {
			subList.add(value);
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
		const snapshot = this.native.toArray();
		let index = 0;

		return {
			hasNext: () => index < snapshot.length,
			next: () => {
				if (index >= snapshot.length) {
					throw new Error("No more elements");
				}
				return snapshot[index++] as T;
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
			.map((element) => String(element))
			.join(", ")}]`;
	}

	/**
	 * Returns a reverse iterator over the elements in the list (from tail to head).
	 */
	reverseIterator(): Iterator<T> {
		const snapshot = this.native.reverseToArray();
		let index = 0;

		return {
			hasNext: () => index < snapshot.length,
			next: () => {
				if (index >= snapshot.length) {
					throw new Error("No more elements");
				}
				return snapshot[index++] as T;
			},
		};
	}
}
