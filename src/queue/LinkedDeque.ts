import {
	AbstractDeque,
	type TypeValidationOptions,
} from "../abstracts/AbstractDeque";
import type { Deque } from "../interfaces/Deque";
import type { Iterator } from "../interfaces/Iterator";
import { getQueueNative, type NativeDequeInstance } from "../native/queue";

/**
 * A linked list-based Deque implementation backed by a native NAPI-RS doubly-linked arena.
 * Supports O(1) insertion and removal at both ends with runtime type validation.
 */
export class LinkedDeque<T> extends AbstractDeque<T> implements Deque<T> {
	private readonly native: NativeDequeInstance<T>;

	constructor(options?: TypeValidationOptions<T>) {
		super(options);
		const { NativeLinkedDeque } = getQueueNative();
		this.native = new NativeLinkedDeque<T>();
	}

	override addFirst(element: T): void {
		if (this.strict) {
			this.validateElementType(element, () =>
				this.createValidationContext(
					"addFirst",
					"deque element at the front",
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
					"deque element at the back",
					element,
					this.native.size()
				)
			);
		}
		this.native.addLast(element);
	}

	override offerFirst(element: T): boolean {
		this.addFirst(element);
		return true;
	}

	override offerLast(element: T): boolean {
		this.addLast(element);
		return true;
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

	override pollFirst(): T | undefined {
		const value = this.native.pollFirst();
		if (this.native.isEmpty()) {
			this.resetTypeInference();
		}
		return value;
	}

	override pollLast(): T | undefined {
		const value = this.native.pollLast();
		if (this.native.isEmpty()) {
			this.resetTypeInference();
		}
		return value;
	}

	override getFirst(): T {
		return this.native.getFirst();
	}

	override getLast(): T {
		return this.native.getLast();
	}

	override peekFirst(): T | undefined {
		return this.native.peekFirst();
	}

	override peekLast(): T | undefined {
		return this.native.peekLast();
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

	override remove(element: T): boolean {
		const removed = this.native.remove(element);
		if (this.native.isEmpty()) {
			this.resetTypeInference();
		}
		return removed;
	}

	override removeLastOccurrence(element: T): boolean {
		const removed = this.native.removeLastOccurrence(element);
		if (removed && this.native.isEmpty()) {
			this.resetTypeInference();
		}
		return removed;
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

	override descendingIterator(): Iterator<T> {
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

	override toArray(): T[] {
		return this.native.toArray();
	}
}
