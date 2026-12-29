import { loadNativeModule } from "./loader";

export interface NativeListInstance<T> {
	add(element: T): boolean;
	addBatch?(elements: T[]): boolean;
	addFirst(element: T): void;
	addLast(element: T): void;
	addAt(index: number, element: T): void;
	get(index: number): T;
	getFirst(): T;
	getLast(): T;
	set(index: number, element: T): T;
	remove(element: T): boolean;
	removeAt(index: number): T;
	removeFirst(): T;
	removeLast(): T;
	indexOf(element: T): number;
	lastIndexOf(element: T): number;
	contains(element: T): boolean;
	size(): number;
	isEmpty(): boolean;
	clear(): void;
	slice(fromIndex: number, toIndex: number): T[];
	toArray(): T[];
}

export interface NativeLinkedListInstance<T> extends NativeListInstance<T> {
	reverseToArray(): T[];
}

export interface ListNativeBindings {
	NativeArrayList: new <T>() => NativeListInstance<T>;
	NativeLinkedList: new <T>() => NativeLinkedListInstance<T>;
}

let bindings: ListNativeBindings | undefined;

export function getListNative(): ListNativeBindings {
	if (!bindings) {
		bindings = loadNativeModule<ListNativeBindings>("list");
	}
	return bindings;
}
