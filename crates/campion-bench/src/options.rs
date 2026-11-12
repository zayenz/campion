//! The options of a manifest entry, which configure the adapter that runs it.

use std::collections::BTreeMap;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// The `options` table of a manifest entry, such as `{ k = 15, seed = 1 }`.
///
/// The table holds scalar values only. Each solver's dispatch arm in
/// `campion-bench` reads it with [`Options::parse`] into a struct of the keys
/// it accepts, so an unknown key or a mistyped value is refused by name. An
/// entry without the table has empty options.
#[derive(Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct Options(BTreeMap<String, OptionValue>);

/// One value of an [`Options`] table. A TOML array, table or date-time is none
/// of these, so a manifest that holds one fails to load.
#[derive(Debug, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum OptionValue {
    Integer(i64),
    Float(f64),
    Boolean(bool),
    Text(String),
}

impl Options {
    /// Deserializes the table into a solver's options struct `T`. A struct
    /// with `#[serde(deny_unknown_fields)]` refuses every key it does not
    /// declare.
    pub fn parse<T: DeserializeOwned>(&self) -> Result<T, String> {
        let table = toml::Value::try_from(self).map_err(|error| error.to_string())?;
        table.try_into().map_err(|error| error.to_string())
    }

    /// Checks that every value can be written to a JSON record. TOML allows
    /// `nan` and `inf`, and JSON holds neither.
    pub fn validate(&self) -> Result<(), String> {
        match self
            .0
            .iter()
            .find(|(_, value)| matches!(value, OptionValue::Float(float) if !float.is_finite()))
        {
            Some((key, _)) => Err(format!("'{key}' is not a finite number")),
            None => Ok(()),
        }
    }
}
