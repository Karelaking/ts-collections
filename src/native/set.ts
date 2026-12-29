import { loadNativeModule } from "./loader";

export interface NativeHashSetInstance<T> {
	add(element: T): boolean;
	remove(element: T): boolean;
	contains(element: T): boolean;
	size(): number;
	isEmpty(): boolean;
	clear(): void;
	toArray(): T[];
}

export interface NativeTreeSetInstance<T> extends NativeHashSetInstance<T> {
	descendingToArray(): T[];
	first(): T;
	last(): T;
	pollFirst(): T | undefined;
	pollLast(): T | undefined;
	lower(element: T): T | undefined;
	floor(element: T): T | undefined;
	ceiling(element: T): T | undefined;
	higher(element: T): T | undefined;
	subSetValues(
		fromElement: T,
		toElement: T,
		fromInclusive: boolean,
		toInclusive: boolean
	): T[];
	headSetValues(toElement: T, inclusive: boolean): T[];
	tailSetValues(fromElement: T, inclusive: boolean): T[];
	retainValues(keepValues: T[]): boolean;
}

export interface SetNativeBindings {
	NativeHashSet: new <T>() => NativeHashSetInstance<T>;
	NativeTreeSet: new <T>(
		comparator?: ((a: T, b: T) => number) | undefined
	) => NativeTreeSetInstance<T>;
}

let bindings: SetNativeBindings | undefined;

export function getSetNative(): SetNativeBindings {
	if (!bindings) {
		bindings = loadNativeModule<SetNativeBindings>("set");
	}
	return bindings;
}
