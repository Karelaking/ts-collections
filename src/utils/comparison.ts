import { ComparatorRequiredError } from "../errors";
import { getUtilsNative } from "../native/utils";

/**
 * Compares two comparable values using a predictable ordering backed by the
 * modular Rust `utils` NAPI-RS addon.
 *
 * Supports null, undefined, numbers, strings (UTF-16 code-unit order), bigints,
 * booleans, and Date objects. For other types, callers should supply a custom
 * comparator.
 */
export function compareComparableValues<T>(
	a: T,
	b: T,
	subject = "element"
): number {
	try {
		return getUtilsNative().compareComparableValues(a, b, subject);
	} catch (error) {
		if (
			error instanceof Error &&
			error.message.includes("Comparator is required for non-primitive")
		) {
			throw new ComparatorRequiredError(
				{
					collectionType: "Comparable",
					operation: "compare",
				},
				subject,
				error
			);
		}
		throw error;
	}
}
