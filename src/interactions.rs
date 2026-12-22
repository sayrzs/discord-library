use crate::{Error, Http, Request, Result, Value, json};
pub fn reply(mut data: Value, ephemeral: bool) -> Value {
    if ephemeral && data.is_object() {
        data["flags"] = json!(data["flags"].as_u64().unwrap_or(0) | 64)
    }
    let mut body = json!({"type":4});
    body["data"] = data;
    body
}
pub fn defer(ephemeral: bool) -> Value {
    json!({"type":5,"data":{"flags":if ephemeral{64}else{0}}})
}
pub fn update(data: Value) -> Value {
    let mut body = json!({"type":7});
    body["data"] = data;
    body
}
pub fn autocomplete(choices: Vec<Value>) -> Value {
    let mut body = json!({"type":8,"data":{}});
    body["data"]["choices"] = Value::Array(choices);
    body
}
pub fn respond(http: &Http, event: &Value, callback: Value) -> Result<Request> {
    let id = event["id"]
        .as_str()
        .ok_or(Error::Invalid("interaction id"))?;
    let token = event["token"]
        .as_str()
        .ok_or(Error::Invalid("interaction token"))?;
    Ok(http.create_interaction_response(id, token).json(callback))
}
/// Find a submitted field under a label or legacy action row.
pub fn submitted<'a>(data: &'a Value, id: &str) -> Option<&'a Value> {
    for item in data["components"].as_array()? {
        if let Some(c) = item.get("component")
            && c["custom_id"] == id
        {
            return Some(c);
        }
        if item["custom_id"] == id {
            return Some(item);
        }
        if let Some(c) = submitted(item, id) {
            return Some(c);
        }
    }
    None
}

/// Read a scalar or a list from a submitted radio, checkbox, select, input, upload or color picker.
pub fn answer<'a>(data: &'a Value, id: &str) -> Option<&'a Value> {
    let field = submitted(data, id)?;
    field.get("value").or_else(|| field.get("values"))
}
/// Look up attachment metadata for a modal file upload, in selection order.
pub fn uploaded<'a>(data: &'a Value, id: &str) -> Vec<&'a Value> {
    let Some(field) = submitted(data, id).filter(|f| f["type"] == 19) else {
        return vec![];
    };
    field["values"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|key| data["resolved"]["attachments"].get(key.as_str()?))
        .collect()
}
