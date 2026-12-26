//! Website link previews have stricter rules than bot messages.
use super::{Checks, ensure};
use crate::{Error, Result, Value, json};
fn web(url: &Value) -> Result<()> {
    ensure(
        url.as_str().is_some_and(|s| {
            s.len() <= 2048
                && reqwest::Url::parse(s)
                    .is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.has_host())
        }),
        "preview requires a public HTTP(S) URL",
    )
}
fn children(v: &Value, count: &mut usize) -> Result<()> {
    for child in v["components"]
        .as_array()
        .ok_or(Error::Invalid("preview children"))?
    {
        walk(child, count)?
    }
    Ok(())
}
fn walk(v: &Value, count: &mut usize) -> Result<()> {
    match v["type"].as_u64() {
        Some(1 | 9 | 17) => {
            children(v, count)?;
            if let Some(a) = v.get("accessory") {
                walk(a, count)?
            }
        }
        Some(kind @ (24 | 25)) => {
            let key = if kind == 24 { "items" } else { "groups" };
            for entry in v[key].as_array().ok_or(Error::Invalid(key))? {
                children(entry, count)?
            }
        }
        Some(kind @ (2 | 26)) => {
            let menu = kind == 26;
            let style = if menu { 3 } else { 5 };
            ensure(
                v["style"] == style
                    && v.as_object().is_some_and(|m| {
                        m.keys().all(|k| {
                            matches!(
                                k.as_str(),
                                "type" | "id" | "style" | "label" | "url" | "emoji" | "disabled"
                            ) || (menu && k == "description")
                        })
                    }),
                "preview buttons and menu actions must be links",
            )?;
            web(&v["url"])?;
        }
        Some(10 | 14) => {}
        Some(11) => web(&v["media"]["url"])?,
        Some(12) => {
            for item in v["items"]
                .as_array()
                .ok_or(Error::Invalid("preview gallery"))?
            {
                *count += 1;
                ensure(*count <= 10, "preview gallery total")?;
                web(&item["media"]["url"])?;
            }
        }
        _ => return Err(Error::Invalid("unsupported link preview component")),
    }
    Ok(())
}
/// JSON for an external discord:component-embed file or an inline script.
pub fn component_embed(container: Value) -> Result<String> {
    Checks::default().visit(&container, &[17])?;
    walk(&container, &mut 0)?;
    let mut root = json!({});
    root["component"] = container;
    let data = serde_json::to_string(&root)?.replace('<', r"\u003c");
    ensure(data.len() <= 3000, "preview exceeds 3000 bytes")?;
    Ok(data)
}
/// Place this in the server-rendered head alongside Open Graph fallback tags.
pub fn embed_script(container: Value) -> Result<String> {
    let body = component_embed(container)?;
    Ok(format!(
        r#"<script id="discord:component-embed" type="application/json">{body}</script>"#
    ))
}
