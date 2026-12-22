//! Chain optional Discord fields on the values returned by the component constructors.
use crate::{Value, json};

#[derive(Clone, Copy)]
pub enum DefaultValue<'a> {
    User(&'a str),
    Role(&'a str),
    Channel(&'a str),
}
impl DefaultValue<'_> {
    fn json(self) -> Value {
        let (kind, id) = match self {
            Self::User(id) => ("user", id),
            Self::Role(id) => ("role", id),
            Self::Channel(id) => ("channel", id),
        };
        json!({"type":kind,"id":id})
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThumbnailSize {
    LargeResponsive = 0,
    Large = 1,
    MediumResponsive = 2,
    Medium = 3,
    Small = 4,
}

pub trait ComponentExt: Sized {
    fn with(self, key: &str, value: impl Into<Value>) -> Self;
    fn component_id(self, id: u32) -> Self {
        self.with("id", id)
    }
    fn description(self, text: &str) -> Self {
        self.with("description", text)
    }
    fn placeholder(self, text: &str) -> Self {
        self.with("placeholder", text)
    }
    fn required(self, yes: bool) -> Self {
        self.with("required", yes)
    }
    fn disabled(self, yes: bool) -> Self {
        self.with("disabled", yes)
    }
    fn spoiler(self, yes: bool) -> Self {
        self.with("spoiler", yes)
    }
    fn expanded(self, yes: bool) -> Self {
        self.with("expanded", yes)
    }
    fn selected(self, yes: bool) -> Self {
        self.with("default", yes)
    }
    fn default_color(self, rgb: u32) -> Self {
        self.with("default", rgb)
    }
    fn prefill(self, text: &str) -> Self {
        self.with("value", text)
    }
    fn length_range(self, min: u16, max: u16) -> Self {
        self.with("min_length", min).with("max_length", max)
    }
    fn choices(self, min: u8, max: u8) -> Self {
        self.with("min_values", min).with("max_values", max)
    }
    fn thumbnail_size(self, size: ThumbnailSize) -> Self {
        self.with("size", size as u8)
    }
    /// Extension filters help the user pick files. Validate file contents separately.
    fn file_types(self, kinds: &[&str]) -> Self {
        self.with(
            "file_types",
            Value::Array(
                kinds
                    .iter()
                    .map(|s| Value::String(s.to_ascii_lowercase()))
                    .collect(),
            ),
        )
    }
    fn channel_types(self, kinds: &[u8]) -> Self {
        self.with("channel_types", json!(kinds))
    }
    fn defaults(self, values: &[DefaultValue<'_>]) -> Self {
        self.with(
            "default_values",
            Value::Array(values.iter().map(|v| v.json()).collect()),
        )
    }
    fn emoji(self, name: &str) -> Self {
        self.with("emoji", json!({"name":name}))
    }
    fn custom_emoji(self, id: &str, name: &str, animated: bool) -> Self {
        self.with("emoji", json!({"id":id,"name":name,"animated":animated}))
    }
    fn group_title(self, label: &str) -> Self {
        self.with("label", label)
    }
    fn divider(self, visible: bool) -> Self {
        self.with("divider", visible)
    }
}
impl ComponentExt for Value {
    fn with(mut self, key: &str, value: impl Into<Value>) -> Self {
        if let Some(map) = self.as_object_mut() {
            map.insert(key.into(), value.into());
        }
        self
    }
}
pub fn danger_action(id: &str, name: &str) -> Value {
    super::action(id, name).with("style", 2)
}
pub fn emoji_button(id: &str, name: &str, style: super::Style) -> Value {
    json!({"type":2,"custom_id":id,"style":style as u8,"emoji":{"name":name}})
}
