//! Compose native Discord JSON. Optional fields can be set by indexing the returned Value.
mod options;
mod preview;
pub use options::*;
pub use preview::{component_embed, embed_script};
mod rules;
use crate::{Error, Result, Value, json};
use std::collections::HashSet;
pub const V2: u32 = 1 << 15;
#[derive(Clone, Copy)]
pub enum Style {
    Primary = 1,
    Secondary,
    Success,
    Danger,
}
#[derive(Clone, Copy)]
pub enum Select {
    User = 5,
    Role,
    Mentionable,
    Channel,
}
pub fn row(children: Vec<Value>) -> Value {
    {
        let mut obj = json!({"type":1,"components":null});
        obj["components"] = Value::Array(children);
        obj
    }
}
pub fn button(id: &str, label: &str, style: Style) -> Value {
    json!({"type":2,"custom_id":id,"label":label,"style":style as u8})
}
pub fn link(url: &str, label: &str) -> Value {
    json!({"type":2,"style":5,"label":label,"url":url})
}
pub fn premium(sku: &str) -> Value {
    json!({"type":2,"style":6,"sku_id":sku})
}
pub fn option(label: &str, value: &str) -> Value {
    json!({"label":label,"value":value})
}
pub fn string_select(id: &str, options: Vec<Value>) -> Value {
    {
        let mut obj = json!({"type":3,"custom_id":id,"options":null});
        obj["options"] = Value::Array(options);
        obj
    }
}
pub fn input(id: &str, multiline: bool) -> Value {
    json!({"type":4,"custom_id":id,"style":if multiline {2}else{1}})
}
pub fn select(id: &str, kind: Select) -> Value {
    json!({"type":kind as u8,"custom_id":id})
}
pub fn section(lines: Vec<Value>, accessory: Value) -> Value {
    {
        let mut obj = json!({"type":9,"components":null,"accessory":null});
        obj["components"] = Value::Array(lines);
        obj["accessory"] = accessory;
        obj
    }
}
pub fn text(content: &str) -> Value {
    json!({"type":10,"content":content})
}
pub fn thumbnail(url: &str) -> Value {
    json!({"type":11,"media":{"url":url}})
}
pub fn media(url: &str) -> Value {
    json!({"media":{"url":url}})
}
pub fn gallery(items: Vec<Value>) -> Value {
    {
        let mut obj = json!({"type":12,"items":null});
        obj["items"] = Value::Array(items);
        obj
    }
}
pub fn file(filename: &str) -> Value {
    json!({"type":13,"file":{"url":format!("attachment://{filename}")}})
}
pub fn separator(large: bool) -> Value {
    json!({"type":14,"divider":true,"spacing":if large{2}else{1}})
}
pub fn container(children: Vec<Value>, accent: Option<u32>) -> Value {
    let mut v = {
        let mut obj = json!({"type":17,"components":null});
        obj["components"] = Value::Array(children);
        obj
    };
    if let Some(c) = accent {
        v["accent_color"] = json!(c)
    }
    v
}
pub fn label(title: &str, child: Value) -> Value {
    {
        let mut obj = json!({"type":18,"label":title,"component":null});
        obj["component"] = child;
        obj
    }
}
pub fn upload(id: &str) -> Value {
    json!({"type":19,"custom_id":id})
}
pub fn radio(id: &str, options: Vec<Value>) -> Value {
    {
        let mut obj = json!({"type":21,"custom_id":id,"options":null});
        obj["options"] = Value::Array(options);
        obj
    }
}
pub fn checkboxes(id: &str, options: Vec<Value>) -> Value {
    {
        let mut obj = json!({"type":22,"custom_id":id,"options":null});
        obj["options"] = Value::Array(options);
        obj
    }
}
pub fn checkbox(id: &str, checked: bool) -> Value {
    json!({"type":23,"custom_id":id,"default":checked})
}
pub fn fold(title: &str, children: Vec<Value>) -> Value {
    {
        let mut obj = json!({"label":title,"components":null});
        obj["components"] = Value::Array(children);
        obj
    }
}
pub fn collapsible(items: Vec<Value>) -> Value {
    {
        let mut obj = json!({"type":24,"items":null});
        obj["items"] = Value::Array(items);
        obj
    }
}
pub fn group(items: Vec<Value>) -> Value {
    {
        let mut obj = json!({"components":null});
        obj["components"] = Value::Array(items);
        obj
    }
}
pub fn overflow(groups: Vec<Value>) -> Value {
    {
        let mut obj = json!({"type":25,"groups":null});
        obj["groups"] = Value::Array(groups);
        obj
    }
}
pub fn action(id: &str, label: &str) -> Value {
    json!({"type":26,"custom_id":id,"label":label})
}
pub fn action_link(url: &str, label: &str) -> Value {
    json!({"type":26,"style":3,"url":url,"label":label})
}
pub fn color_picker(id: &str) -> Value {
    json!({"type":28,"custom_id":id})
}

fn ensure(ok: bool, reason: &'static str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Error::Invalid(reason))
    }
}
fn length(s: &str, max: usize) -> bool {
    !s.is_empty() && s.chars().count() <= max
}
fn field(v: &Value, key: &'static str, max: usize) -> Result<()> {
    ensure(v[key].as_str().is_some_and(|s| length(s, max)), key)
}
fn array<'a>(v: &'a Value, key: &'static str, min: usize, max: usize) -> Result<&'a [Value]> {
    let a = v[key].as_array().ok_or(Error::Invalid(key))?;
    ensure((min..=max).contains(&a.len()), key)?;
    Ok(a)
}
#[derive(Default)]
struct Checks<'a> {
    modal: bool,
    count: usize,
    chars: usize,
    ids: HashSet<&'a str>,
    numeric: HashSet<u64>,
}
const BLOCK: &[u64] = &[1, 9, 10, 12, 13, 14];
impl<'a> Checks<'a> {
    fn visit(&mut self, v: &'a Value, allowed: &[u64]) -> Result<()> {
        self.count += 1;
        ensure(self.count <= 40, "more than 40 components")?;
        let k = v["type"].as_u64().ok_or(Error::Invalid("component type"))?;
        ensure(allowed.contains(&k), "component placement")?;
        if let Some(id) = v.get("id") {
            let n = id.as_u64().ok_or(Error::Invalid("id"))?;
            ensure(
                n <= u32::MAX as u64 && (n == 0 || self.numeric.insert(n)),
                "component id",
            )?
        }
        rules::validate(v, k, self.modal)?;
        let style = v["style"].as_u64().unwrap_or(1);
        let interactive = match k {
            2 => style < 5,
            26 => style != 3,
            3..=8 | 19 | 21..=23 | 28 => true,
            _ => false,
        };
        if interactive {
            field(v, "custom_id", 100)?;
            ensure(
                self.ids.insert(v["custom_id"].as_str().unwrap()),
                "duplicate custom_id",
            )?;
        }
        if matches!(k, 2 | 26) {
            ensure(
                if k == 2 {
                    (1..=6).contains(&style)
                } else {
                    (1..=3).contains(&style)
                },
                "style",
            )?;
            if !interactive {
                ensure(v.get("custom_id").is_none(), "unexpected custom_id")?;
                if style == 6 {
                    field(v, "sku_id", 32)?
                } else {
                    field(v, "url", 512)?
                }
            } else {
                ensure(v.get("url").is_none(), "unexpected url")?
            }
            if k == 26 || (style != 6 && v["emoji"].is_null()) {
                field(v, "label", 80)?
            }
        }
        for key in match k {
            17 => Some("accent_color"),
            28 => Some("default"),
            _ => None,
        }
        .iter()
        {
            if let Some(c) = v.get(*key) {
                ensure(c.as_u64().is_some_and(|n| n <= 0xffffff), "RGB color")?
            }
        }
        match k {
            1 => {
                let a = array(v, "components", 1, 5)?;
                for child in a {
                    self.visit(
                        child,
                        if a.len() == 1 {
                            &[2, 3, 5, 6, 7, 8, 25]
                        } else {
                            &[2, 25]
                        },
                    )?
                }
            }
            3 | 21 | 22 => {
                let opts = array(
                    v,
                    "options",
                    if k == 21 { 2 } else { 1 },
                    if k == 3 { 25 } else { 10 },
                )?;
                rules::options(v, k, opts)?;
            }
            9 => {
                for child in array(v, "components", 1, 3)? {
                    self.visit(child, &[10])?
                }
                self.visit(&v["accessory"], &[2, 11, 25])?
            }
            10 => {
                field(v, "content", 4000)?;
                self.chars += v["content"].as_str().unwrap().chars().count();
                ensure(self.chars <= 4000, "combined text length")?
            }

            17 => {
                for child in array(v, "components", 1, 40)? {
                    self.visit(child, &[1, 9, 10, 12, 13, 14, 24])?
                }
            }
            18 => {
                field(v, "label", 45)?;
                self.visit(&v["component"], &[3, 4, 5, 6, 7, 8, 19, 21, 22, 23, 28])?
            }
            24 => {
                for item in array(v, "items", 1, 10)? {
                    field(item, "label", 100)?;
                    for child in array(item, "components", 1, 40)? {
                        self.visit(child, BLOCK)?
                    }
                }
            }
            25 => {
                let mut n = 0;
                for g in array(v, "groups", 1, 8)? {
                    for child in array(g, "components", 1, 8)? {
                        n += 1;
                        self.visit(child, &[26])?
                    }
                }
                ensure(n <= 8, "overflow menu size")?
            }
            _ => {}
        }
        Ok(())
    }
}
pub fn message(children: Vec<Value>) -> Result<Value> {
    ensure(!children.is_empty(), "empty message")?;
    let mut checks = Checks::default();
    for child in &children {
        checks.visit(child, &[1, 9, 10, 12, 13, 14, 17, 24])?
    }
    Ok({
        let mut obj = json!({"flags":V2,"components":null,"allowed_mentions":{"parse":[]}});
        obj["components"] = Value::Array(children);
        obj
    })
}
/// Full type 9 response for an interaction callback.
pub fn modal(id: &str, title: &str, children: Vec<Value>) -> Result<Value> {
    ensure(
        length(id, 100) && length(title, 45) && (1..=5).contains(&children.len()),
        "modal metadata",
    )?;
    let mut checks = Checks {
        modal: true,
        ..Default::default()
    };
    for child in &children {
        checks.visit(child, &[10, 18])?
    }
    Ok({
        let mut obj = json!({"type":9,"data":{"custom_id":id,"title":title,"components":null}});
        obj["data"]["components"] = Value::Array(children);
        obj
    })
}

impl crate::Http {
    /// Build a webhook request with with_components enabled, including for non-app webhooks.
    pub fn webhook_card(
        &self,
        id: &str,
        token: &str,
        blocks: Vec<Value>,
    ) -> Result<crate::Request> {
        Ok(self
            .execute_webhook(id, token)
            .query("with_components", true)
            .json(message(blocks)?))
    }
    /// Send a V2 message. Attach any referenced files before calling send.
    pub fn send_card(&self, channel: &str, blocks: Vec<Value>) -> Result<crate::Request> {
        Ok(self.create_message(channel).json(message(blocks)?))
    }
}
