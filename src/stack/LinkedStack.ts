import {
	AbstractStack,
	type TypeValidationOptions,
} from "../abstracts/AbstractStack";
import type { Iterator } from "../interfaces/Iterator";
import type { Stack } from "../interfaces/Stack";
import { getStackNative, type NativeStackInstance } from "../native/stack";

/**
 * A linked list-based Stack implementation backed by a native NAPI-RS LIFO engine.
 * Provides O(1) push, pop, and peek with automatic runtime type validation.
 */
export class LinkedStack<T> extends AbstractStack<T> implements Stack<T> {
	private readonly native: NativeStackInstance<T>;

	constructor(options?: TypeValidationOptions<T>) {
		super(options);
		const { NativeLinkedStack } = getStackNative();
		this.native = new NativeLinkedStack<T>();
	}

	override push(element: T): boolean {
		if (this.strict) {
			this.validateElementType(element, () =>
				this.createValidationContext(
					"push",
					"stack element",
					element,
					this.native.size()
				)
			);
		}
		return this.native.push(element);
	}

	override pop(): T | undefined {
		if (this.native.isEmpty()) {
			return;
		}
		const value = this.native.pop();
		if (this.native.isEmpty()) {
			this.resetTypeInference();
		}
		return value;
	}

	override peek(): T | undefined {
		if (this.native.isEmpty()) {
			return;
		}
		return this.native.peek();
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

	override get length(): number {
		return this.size();
	}

	override toArray(): T[] {
		return this.native.toArray();
	}
}
