import { loadNativeModule } from "./loader";

export interface NativeQueueInstance<T> {
	offer(element: T): boolean;
	poll(): T | undefined;
	peek(): T | undefined;
	size(): number;
	isEmpty(): boolean;
	clear(): void;
	contains(element: T): boolean;
	remove(element: T): boolean;
	toArray(): T[];
}

export interface NativeDequeInstance<T> {
	addFirst(element: T): void;
	addLast(element: T): void;
	removeFirst(): T;
	removeLast(): T;
	pollFirst(): T | undefined;
	pollLast(): T | undefined;
	getFirst(): T;
	getLast(): T;
	peekFirst(): T | undefined;
	peekLast(): T | undefined;
	size(): number;
	isEmpty(): boolean;
	clear(): void;
	contains(element: T): boolean;
	remove(element: T): boolean;
	removeLastOccurrence(element: T): boolean;
	toArray(): T[];
	descendingToArray(): T[];
}

export interface QueueNativeBindings {
	NativeLinkedQueue: new <T>() => NativeQueueInstance<T>;
	NativeLinkedDeque: new <T>() => NativeDequeInstance<T>;
	NativePriorityQueue: new <T>(
		comparator?: ((a: T, b: T) => number) | undefined
	) => NativeQueueInstance<T>;
}

let bindings: QueueNativeBindings | undefined;

export function getQueueNative(): QueueNativeBindings {
	if (!bindings) {
		bindings = loadNativeModule<QueueNativeBindings>("queue");
	}
	return bindings;
}
