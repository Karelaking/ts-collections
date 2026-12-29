import {
	AbstractQueue,
	type TypeValidationOptions,
} from "../abstracts/AbstractQueue";
import { CollectionEmptyError } from "../errors";
import type { Iterator } from "../interfaces/Iterator";
import type { Queue } from "../interfaces/Queue";
import { getQueueNative, type NativeQueueInstance } from "../native/queue";

/**
 * A linked list-based Queue implementation backed by a native NAPI-RS FIFO arena.
 * Provides O(1) enqueue and dequeue operations with automatic runtime type validation.
 */
export class LinkedQueue<T> extends AbstractQueue<T> implements Queue<T> {
	private readonly native: NativeQueueInstance<T>;

	constructor(options?: TypeValidationOptions<T>) {
		super(options);
		const { NativeLinkedQueue } = getQueueNative();
		this.native = new NativeLinkedQueue<T>();
	}

	override offer(element: T): boolean {
		if (this.strict) {
			this.validateElementType(element, () =>
				this.createValidationContext(
					"offer",
					"queue element",
					element,
					this.native.size()
				)
			);
		}
		return this.native.offer(element);
	}

	override dequeue(): T | undefined {
		return this.native.poll();
	}

	override poll(): T | undefined {
		return this.native.poll();
	}

	override element(): T {
		if (this.native.isEmpty()) {
			throw new CollectionEmptyError("element", {
				collectionType: "LinkedQueue",
				operation: "element",
			});
		}
		return this.native.peek() as T;
	}

	override peek(): T | undefined {
		return this.native.peek();
	}

	override size(): number {
		return this.native.size();
	}

	override clear(): void {
		this.native.clear();
	}

	override contains(element: T): boolean {
		return this.native.contains(element);
	}

	override remove(element: T): boolean {
		return this.native.remove(element);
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
}
