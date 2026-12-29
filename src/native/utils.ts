import { loadNativeModule } from "./loader";

export interface UtilsNativeBindings {
	compareComparableValues<T>(a: T, b: T, subject?: string): number;
	describeType(value: unknown): string;
	isSensitiveKey(key: string): boolean;
}

let bindings: UtilsNativeBindings | undefined;

export function getUtilsNative(): UtilsNativeBindings {
	if (!bindings) {
		bindings = loadNativeModule<UtilsNativeBindings>("utils");
	}
	return bindings;
}
