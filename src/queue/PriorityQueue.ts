import {
	AbstractQueue,
	type TypeValidationOptions,
} from "../abstracts/AbstractQueue";
import { CollectionEmptyError } from "../errors";
import type { Iterator } from "../interfaces/Iterator";
import type { Queue } from "../interfaces/Queue";
import { getQueueNative, type NativeQueueInstance } from "../native/queue";

export interface PriorityQueueOptions<T> extends TypeValidationOptions<T> {
	comparator?: (a: T, b: T) => number;
}

/**
 * A priority-based queue implementation backed by a native NAPI-RS binary min-heap.
 *
 * Default behavior is min-heap ordering for comparable primitive/date/bigint values.
 * For custom ordering or non-primitive values, provide a comparator.
 */
export class PriorityQueue<T> extends AbstractQueue<T> implements Queue<T> {
	private readonly native: NativeQueueInstance<T>;

	constructor(options?: PriorityQueueOptions<T>) {
		super(options);
		const { NativePriorityQueue } = getQueueNative();
		this.native = new NativePriorityQueue<T>(options?.comparator);
	}

	override offer(element: T): boolean {
		if (this.strict) {
			this.validateElementType(element, () =>
				this.createValidationContext(
					"offer",
					"priority queue element",
					element,
					this.native.size()
				)
			);
		}
		return this.native.offer(element);
	}

	override dequeue(): T | undefined {
		return this.poll();
	}

	override poll(): T | undefined {
		const value = this.native.poll();
		if (this.native.isEmpty()) {
			this.resetTypeInference();
		}
		return value;
	}

	override element(): T {
		if (this.native.isEmpty()) {
			throw new CollectionEmptyError("element", {
				collectionType: "PriorityQueue",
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
		this.resetTypeInference();
	}

	override contains(element: T): boolean {
		return this.native.contains(element);
	}

	override remove(element: T): boolean {
		const removed = this.native.remove(element);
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
