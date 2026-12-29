/**
 * Type System - High-performance native type checking
 *
 * Provides O(1) type detection and validation using numeric codes
 * instead of string comparison. Includes WeakMap caching for objects
 * and fast-path optimization for primitives.
 *
 * Performance: 40-50% faster than string-based type checking
 *
 * @module types
 */

// Collection validation adapter (bridges old and new)
export {
	CollectionValidationAdapter,
	createValidationAdapter,
	type ValidationAdapterConfig,
} from "./CollectionValidationAdapter";
// Type caching
export {
	type CacheStats,
	cachedGetType,
	cachedTypeMatch,
	cachedValidateType,
	globalTypeCache,
	TypeCache,
} from "./TypeCache";
// Type detection
export {
	detectType,
	getTypeInfo,
	getTypeName,
	globalTypeDetector,
	isType,
	TypeDetector,
} from "./TypeDetector";
// Core type system
export {
	clearCustomTypeRegistry,
	DefaultDetectors,
	type DetectionResult,
	GlobalTypeRegistry,
	getAllRegisteredTypes,
	getRegisteredType,
	registerCustomType,
	TYPE_CODE_TO_NAME,
	TYPE_NAME_TO_CODE,
	TypeCategory,
	TypeCode,
	type TypeDetector as TypeDetectorFn,
	type TypeInfo,
	TypeSymbols,
	unregisterCustomType,
} from "./TypeSystem";
// Type validation
export {
	createDisabledValidator,
	createStrictValidator,
	type TypeValidationConfig,
	TypeValidator,
	type ValidationMode,
} from "./TypeValidator";
