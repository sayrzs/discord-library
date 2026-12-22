use super::{array, ensure, field};
use crate::{Error, Result, Value};
use std::collections::HashSet;

fn optional(v: &Value, key: &'static str, max: usize) -> Result<()> {
    if v.get(key).is_some() {
        field(v, key, max)?
    }
    Ok(())
}
fn number(v: &Value, key: &'static str, default: u64) -> Result<u64> {
    match v.get(key) {
        Some(n) => n.as_u64().ok_or(Error::Invalid(key)),
        None => Ok(default),
    }
}
fn boolean(v: &Value, key: &'static str) -> Result<()> {
    ensure(v.get(key).is_none_or(Value::is_boolean), key)
}
fn media(v: &Value) -> Result<()> {
    field(&v["media"], "url", 2048)?;
    if !v["description"].is_null() {
        field(v, "description", 1024)?
    }
    boolean(v, "spoiler")
}
fn check_choices(v: &Value, k: u64, modal: bool) -> Result<()> {
    if v.get("file_types").is_some() {
        ensure(k == 19, "file_types only for uploads")?;
        let mut seen = HashSet::new();
        for entry in array(v, "file_types", 1, 10)? {
            let name = entry.as_str().ok_or(Error::Invalid("file type"))?;
            ensure(
                name.chars().count() <= 16
                    && (matches!(name, "audio" | "video" | "image")
                        || name.strip_prefix('.').is_some_and(|rest| {
                            !rest.is_empty() && !rest.contains(['/', ' ', '\\'])
                        }))
                    && seen.insert(name.to_ascii_lowercase()),
                "invalid or duplicate file type",
            )?;
        }
    }
    let cap = if matches!(k, 19 | 22) { 10 } else { 25 };
    let max = number(
        v,
        "max_values",
        if k == 22 {
            v["options"].as_array().map_or(0, |a| a.len() as u64)
        } else {
            1
        },
    )?;
    let min = number(v, "min_values", 1)?;
    ensure(max > 0 && max <= cap && min <= max, "selection range")?;
    ensure(
        !modal || min > 0 || v["required"] == false,
        "zero minimum requires an optional modal field",
    )?;
    if matches!(k, 3 | 22) {
        ensure(
            v["options"]
                .as_array()
                .is_some_and(|a| a.len() >= max as usize),
            "options fewer than max_values",
        )?
    }
    if v.get("channel_types").is_some() {
        ensure(
            k == 8
                && v["channel_types"]
                    .as_array()
                    .is_some_and(|a| a.iter().all(Value::is_u64)),
            "channel_types",
        )?
    }
    if v.get("default_values").is_some() {
        ensure(matches!(k, 5..=8), "default_values only for entity selects")?;
        for item in array(v, "default_values", min as usize, max as usize)? {
            ensure(
                matches!(
                    (k, item["type"].as_str()),
                    (5 | 7, Some("user")) | (6 | 7, Some("role")) | (8, Some("channel"))
                ),
                "wrong default type",
            )?;
            ensure(
                item["id"]
                    .as_str()
                    .is_some_and(|s| s.parse::<std::num::NonZeroU64>().is_ok()),
                "invalid default snowflake",
            )?;
        }
    }
    Ok(())
}
pub(super) fn validate(v: &Value, k: u64, modal: bool) -> Result<()> {
    if modal {
        ensure(v.get("disabled").is_none(), "disabled in modal")?
    }
    for key in ["disabled", "required", "spoiler"] {
        boolean(v, key)?
    }
    match k {
        2 | 26 => {
            let style = number(v, "style", if k == 2 { 0 } else { 1 })?;
            optional(v, "label", 80)?;
            optional(v, "url", 512)?;
            if k == 26 {
                optional(v, "description", 100)?
            }
            if k == 2 && style == 6 {
                ensure(
                    ["url", "label", "emoji"]
                        .iter()
                        .all(|key| v.get(*key).is_none()),
                    "premium button fields",
                )?
            } else {
                ensure(v.get("sku_id").is_none(), "unexpected sku_id")?
            }
        }
        3 | 5..=8 | 19 | 22 => {
            optional(v, "placeholder", 150)?;
            check_choices(v, k, modal)?;
        }
        4 => {
            ensure(matches!(number(v, "style", 0)?, 1 | 2), "text input style")?;
            ensure(v.get("label").is_none(), "use an outer label")?;
            let (min, max) = (number(v, "min_length", 0)?, number(v, "max_length", 4000)?);
            ensure((1..=4000).contains(&max) && min <= max, "text input length")?;
            optional(v, "placeholder", 100)?;
            if let Some(value) = v.get("value") {
                ensure(
                    value
                        .as_str()
                        .is_some_and(|s| s.chars().count() <= max as usize),
                    "text input value",
                )?
            }
        }
        11 => {
            ensure(number(v, "size", 0)? <= 4, "thumbnail size")?;
            media(v)?;
        }
        12 => {
            for item in array(v, "items", 1, 10)? {
                media(item)?
            }
        }
        13 => ensure(
            v["file"]["url"]
                .as_str()
                .and_then(|s| s.strip_prefix("attachment://"))
                .is_some_and(|s| !s.is_empty()),
            "file requires attachment://",
        )?,
        14 => {
            boolean(v, "divider")?;
            ensure(
                matches!(number(v, "spacing", 1)?, 1 | 2),
                "separator spacing",
            )?
        }
        18 => optional(v, "description", 100)?,
        23 => {
            ensure(v.get("required").is_none(), "checkbox cannot be required")?;
            boolean(v, "default")?
        }
        24 => {
            for item in array(v, "items", 1, 10)? {
                optional(item, "description", 100)?;
                boolean(item, "expanded")?
            }
        }
        25 => {
            for g in array(v, "groups", 1, 8)? {
                optional(g, "label", 80)?
            }
        }
        _ => {}
    }
    Ok(())
}
pub(super) fn options(v: &Value, k: u64, opts: &[Value]) -> Result<()> {
    let mut values = HashSet::new();
    let mut selected = 0;
    for opt in opts {
        field(opt, "label", 100)?;
        field(opt, "value", 100)?;
        optional(opt, "description", 100)?;
        boolean(opt, "default")?;
        ensure(
            values.insert(opt["value"].as_str()),
            "duplicate option value",
        )?;
        if opt["default"] == true {
            selected += 1
        }
    }
    let max = if k == 21 {
        1
    } else {
        number(v, "max_values", if k == 22 { opts.len() as u64 } else { 1 })?
    };
    ensure(selected <= max, "too many default options")
}
