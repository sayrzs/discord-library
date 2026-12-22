//! Application command builders. Validation runs before registration.
use crate::{Error, Result, Value, json};
use std::collections::HashSet;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Kind {
    Subcommand = 1,
    Group,
    String,
    Integer,
    Boolean,
    User,
    Channel,
    Role,
    Mentionable,
    Number,
    Attachment,
}

pub struct Argument {
    kind: Kind,
    value: Value,
    options: Vec<Argument>,
    choices: Vec<Value>,
}
impl Argument {
    pub fn new(kind: Kind, name: &str, description: &str) -> Self {
        Self {
            kind,
            value: json!({"type":kind as u8,"name":name,"description":description}),
            options: vec![],
            choices: vec![],
        }
    }
    pub fn required(mut self) -> Self {
        self.value["required"] = true.into();
        self
    }
    pub fn autocomplete(mut self) -> Self {
        self.value["autocomplete"] = true.into();
        self
    }
    pub fn choice(mut self, name: &str, value: impl Into<Value>) -> Self {
        self.choices.push(json!({"name":name,"value":value.into()}));
        self
    }
    pub fn option(mut self, child: Argument) -> Self {
        self.options.push(child);
        self
    }
    pub fn channel_types(mut self, types: &[u8]) -> Self {
        self.value["channel_types"] = json!(types);
        self
    }
    pub fn file_types(mut self, types: &[&str]) -> Self {
        self.value["file_types"] = json!(types);
        self
    }
}
pub struct Command {
    body: Value,
    options: Vec<Argument>,
}
impl Command {
    pub fn slash(name: &str, description: &str) -> Self {
        Self {
            body: json!({"type":1,"name":name,"description":description}),
            options: vec![],
        }
    }
    pub fn user(name: &str) -> Self {
        Self {
            body: json!({"type":2,"name":name}),
            options: vec![],
        }
    }
    pub fn message(name: &str) -> Self {
        Self {
            body: json!({"type":3,"name":name}),
            options: vec![],
        }
    }
    pub fn permissions(mut self, bits: u64) -> Self {
        self.body["default_member_permissions"] = bits.to_string().into();
        self
    }
    pub fn option(mut self, arg: Argument) -> Self {
        self.options.push(arg);
        self
    }
    pub fn build(mut self) -> Result<Value> {
        let slash = self.body["type"] == 1;
        validate_name(&self.body, slash)?;
        if !self.options.is_empty() {
            if !slash {
                return Err(Error::Invalid("context menus cannot have options"));
            }
            self.body["options"] = build_options(self.options, None)?;
        }
        Ok(self.body)
    }
}
fn valid(v: &Value, max: usize) -> bool {
    v.as_str()
        .is_some_and(|s| !s.trim().is_empty() && s.chars().count() <= max)
}
fn validate_name(v: &Value, slash: bool) -> Result<()> {
    if !valid(&v["name"], 32) {
        return Err(Error::Invalid("command or option name"));
    }
    if slash
        && (!valid(&v["description"], 100)
            || v["name"].as_str().unwrap().chars().any(|c| {
                c.is_uppercase()
                    || c.is_whitespace()
                    || (c.is_ascii() && !c.is_ascii_alphanumeric() && !matches!(c, '-' | '_'))
            }))
    {
        return Err(Error::Invalid("slash command name or description"));
    }
    Ok(())
}
fn build_options(mut args: Vec<Argument>, parent: Option<Kind>) -> Result<Value> {
    use Kind::*;
    if args.len() > 25 {
        return Err(Error::Invalid("too many command options"));
    }
    let branches = matches!(args[0].kind, Subcommand | Group);
    let mut names = HashSet::new();
    args.sort_by_key(|arg| arg.value["required"] != true);
    let mut out = Vec::with_capacity(args.len());
    for arg in args {
        let k = arg.kind;
        let mut v = arg.value;
        validate_name(&v, true)?;
        if !names.insert(v["name"].as_str().unwrap().to_owned()) {
            return Err(Error::Invalid("duplicate option name"));
        }
        if branches != matches!(k, Subcommand | Group)
            || parent == Some(Group) && k != Subcommand
            || parent == Some(Subcommand) && branches
            || k == Group && arg.options.is_empty()
            || branches && v["required"] == true
        {
            return Err(Error::Invalid("subcommand nesting"));
        }
        if !arg.options.is_empty() {
            if !branches {
                return Err(Error::Invalid("only groups and subcommands accept options"));
            }
            v["options"] = build_options(arg.options, Some(k))?;
        }
        if v.get("channel_types").is_some() && k != Channel
            || v.get("file_types").is_some() && k != Attachment
        {
            return Err(Error::Invalid("option filter type"));
        }
        if let Some(filters) = v["file_types"].as_array()
            && (filters.is_empty()
                || filters.len() > 10
                || filters.iter().any(|s| {
                    !s.as_str().is_some_and(|s| {
                        matches!(s, "image" | "video" | "audio")
                            || (s.starts_with('.') && (2..=16).contains(&s.len()))
                    })
                }))
        {
            return Err(Error::Invalid("attachment filter"));
        }
        let auto = v["autocomplete"] == true;
        if (auto || !arg.choices.is_empty()) && !matches!(k, String | Integer | Number)
            || auto && !arg.choices.is_empty()
            || arg.choices.len() > 25
        {
            return Err(Error::Invalid("choices or autocomplete"));
        }
        for c in &arg.choices {
            let value = &c["value"];
            if !valid(&c["name"], 100)
                || !match k {
                    String => valid(value, 100),
                    Integer => value.as_i64().is_some_and(|i| i.unsigned_abs() <= 1 << 53),
                    Number => value
                        .as_f64()
                        .is_some_and(|n| n.abs() <= 9_007_199_254_740_992.),
                    _ => false,
                }
            {
                return Err(Error::Invalid("command choice"));
            }
        }
        if !arg.choices.is_empty() {
            v["choices"] = Value::Array(arg.choices)
        }
        out.push(v);
    }
    Ok(Value::Array(out))
}
