//! Small helpers for client commands: read a named input, return a value.

use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;

pub type Ctx<'a> = hub_app_lib::extension::ExtCtx<'a>;

/// The named input, or a plain error naming what is missing.
pub fn arg<T: DeserializeOwned>(input: &Value, key: &str) -> Result<T, String> {
    let value = input.get(key).cloned().unwrap_or(Value::Null);
    serde_json::from_value(value).map_err(|error| format!("The {key} could not be read. {error}"))
}

/// The named input, or its default when absent.
pub fn opt<T: DeserializeOwned + Default>(input: &Value, key: &str) -> Result<T, String> {
    match input.get(key) {
        None | Some(Value::Null) => Ok(T::default()),
        Some(value) => serde_json::from_value(value.clone()).map_err(|error| format!("The {key} could not be read. {error}")),
    }
}

pub fn out<T: Serialize>(value: T) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|error| error.to_string())
}
