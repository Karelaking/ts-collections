import { describe, expect, it } from "vitest";
import { ComparatorRequiredError } from "../../src/errors";
import { getUtilsNative } from "../../src/native/utils";
import { compareComparableValues } from "../../src/utils/comparison";

describe("Native utils - compareComparableValues", () => {
	it("orders null and undefined before comparable values", () => {
		expect(compareComparableValues(null, null)).toBe(0);
		expect(compareComparableValues(null, undefined)).toBe(-1);
		expect(compareComparableValues(undefined, null)).toBe(1);
		expect(compareComparableValues(undefined, undefined)).toBe(0);
		expect(compareComparableValues(null, 0)).toBe(-1);
		expect(compareComparableValues(0, null)).toBe(1);
		expect(compareComparableValues(undefined, "")).toBe(-1);
		expect(compareComparableValues("", undefined)).toBe(1);
	});

	it("orders numbers, strings (UTF-16), bigints, booleans, and Dates", () => {
		expect(compareComparableValues(2, 10)).toBeLessThan(0);
		expect(compareComparableValues(10, 2)).toBeGreaterThan(0);
		expect(compareComparableValues(5, 5)).toBe(0);
		expect(Number.isNaN(compareComparableValues(Number.NaN, 1))).toBe(true);

		expect(compareComparableValues("apple", "banana")).toBe(-1);
		expect(compareComparableValues("banana", "apple")).toBe(1);
		expect(compareComparableValues("same", "same")).toBe(0);
		// UTF-16 code unit ordering: U+1F600 (lead surrogate 0xD83D) < U+E000
		expect(compareComparableValues("\u{1F600}", "\uE000")).toBe(-1);

		expect(compareComparableValues(-10n, 10n)).toBe(-1);
		expect(compareComparableValues(100000000000000000000n, 99n)).toBe(1);
		expect(compareComparableValues(0n, 0n)).toBe(0);

		expect(compareComparableValues(false, true)).toBe(-1);
		expect(compareComparableValues(true, false)).toBe(1);
		expect(compareComparableValues(true, true)).toBe(0);

		const earlier = new Date("2020-01-01T00:00:00Z");
		const later = new Date("2025-01-01T00:00:00Z");
		expect(compareComparableValues(earlier, later)).toBeLessThan(0);
		expect(compareComparableValues(later, earlier)).toBeGreaterThan(0);
		expect(compareComparableValues(earlier, new Date(earlier.getTime()))).toBe(0);
	});

	it("throws ComparatorRequiredError for non-primitive or mismatched types", () => {
		expect(() => compareComparableValues({ a: 1 }, { a: 2 }, "key")).toThrow(
			ComparatorRequiredError
		);
		expect(() => compareComparableValues({ a: 1 }, { a: 2 }, "key")).toThrow(
			"Comparator is required for non-primitive key types"
		);
		expect(() =>
			compareComparableValues(1 as unknown, "1" as unknown)
		).toThrow(ComparatorRequiredError);
	});
});

describe("Native utils - describeType and isSensitiveKey", () => {
	const { describeType, isSensitiveKey } = getUtilsNative();

	it("classifies JS runtime types accurately", () => {
		expect(describeType(null)).toBe("null");
		expect(describeType(undefined)).toBe("undefined");
		expect(describeType([1, 2])).toBe("array");
		expect(describeType(42)).toBe("number");
		expect(describeType("hello")).toBe("string");
		expect(describeType(true)).toBe("boolean");
		expect(describeType(1n)).toBe("bigint");
		expect(describeType(Symbol("s"))).toBe("symbol");
		expect(describeType({ a: 1 })).toBe("object");
		expect(describeType(() => {})).toBe("function");
	});

	it("detects sensitive keys case-insensitively without regex", () => {
		expect(isSensitiveKey("password")).toBe(true);
		expect(isSensitiveKey("userPASSWORDHash")).toBe(true);
		expect(isSensitiveKey("apiToken")).toBe(true);
		expect(isSensitiveKey("secretKey")).toBe(true);
		expect(isSensitiveKey("credentials")).toBe(true);
		expect(isSensitiveKey("key")).toBe(true);
		expect(isSensitiveKey("username")).toBe(false);
		expect(isSensitiveKey("normalField")).toBe(false);
		expect(isSensitiveKey("")).toBe(false);
	});
});
