//! Consistent N-API error constructors matching `ts-collections` error messages.

use napi::{Error, Result, Status};

pub fn index_out_of_bounds_error(index: i64) -> Error {
    Error::new(
        Status::GenericFailure,
        format!("Index out of bounds: {index}"),
    )
}

pub fn invalid_index_range_error() -> Error {
    Error::new(Status::GenericFailure, "Invalid index range")
}

pub fn collection_empty_error(message: &str) -> Error {
    Error::new(Status::GenericFailure, message)
}

pub fn no_more_elements_error() -> Error {
    Error::new(Status::GenericFailure, "No more elements")
}

pub fn comparator_required_error(subject: &str) -> Error {
    Error::new(
        Status::GenericFailure,
        format!("Comparator is required for non-primitive {subject} types"),
    )
}

pub fn check_napi(status: napi::sys::napi_status, context: &str) -> Result<()> {
    if status == napi::sys::Status::napi_ok {
        Ok(())
    } else {
        Err(Error::new(
            Status::from(status),
            format!("N-API call failed during {context}"),
        ))
    }
}
