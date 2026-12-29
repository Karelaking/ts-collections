import { loadNativeModule } from "./loader";

export interface NativeStackInstance<T> {
	push(element: T): boolean;
	pop(): T | undefined;
	peek(): T | undefined;
	size(): number;
	isEmpty(): boolean;
	clear(): void;
	contains(element: T): boolean;
	remove(element: T): boolean;
	toArray(): T[];
}

export interface StackNativeBindings {
	NativeLinkedStack: new <T>() => NativeStackInstance<T>;
}

let bindings: StackNativeBindings | undefined;

export function getStackNative(): StackNativeBindings {
	if (!bindings) {
		bindings = loadNativeModule<StackNativeBindings>("stack");
	}
	return bindings;
}
