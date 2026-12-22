use cordforge::{Value, components::*, interactions, json};

fn form(child: Value) -> bool {
    modal("form", "Setup", vec![label("Choose", child)]).is_ok()
}
#[test]
fn all_entity_selects_in_both_contexts() {
    for (kind, default) in [
        (Select::Role, DefaultValue::Role("12")),
        (Select::User, DefaultValue::User("13")),
        (Select::Channel, DefaultValue::Channel("14")),
        (Select::Mentionable, DefaultValue::Role("12")),
    ] {
        let menu = select("id", kind)
            .choices(1, 2)
            .defaults(&[default])
            .placeholder("Select");
        assert!(form(menu.clone()));
        assert!(message(vec![row(vec![menu])]).is_ok());
    }
    assert!(!form(
        select("id", Select::Role).defaults(&[DefaultValue::User("15")])
    ));
    assert!(!form(select("id", Select::User).disabled(false)));
    assert!(form(string_select(
        "colors",
        vec![option("Red", "r").emoji("🔴")]
    )));
}
#[test]
fn modal_limits_and_defaults() {
    assert!(form(color_picker("rgb").default_color(0xffffff)));
    assert!(!form(color_picker("rgb").default_color(0x1000000)));
    assert!(!form(checkbox("check", false).required(true)));
    assert!(!form(
        checkboxes("checks", vec![option("A", "a")]).choices(1, 2)
    ));
    assert!(!form(radio(
        "choice",
        vec![
            option("A", "a").selected(true),
            option("B", "b").selected(true)
        ]
    )));
    assert!(!form(radio(
        "choice",
        vec![option("A", "a"), option("B", "a")]
    )));
    assert!(form(upload("file").required(false).choices(0, 10)));
    assert!(!form(upload("file").choices(0, 10)));
    assert!(!form(upload("file").choices(1, 11)));
    assert!(!form(input("a", false).length_range(10, 9)));
    assert!(!form(input("a", false).placeholder(&"x".repeat(101))));
    assert!(form(
        input("a", false).length_range(1, 80).prefill("Support")
    ));
}
#[test]
fn submitted_values_preserve_false_zero_null_and_uploaded_files() {
    let data = json!({"components":[
 {"component":{"type":23,"custom_id":"ok","value":false}},
 {"component":{"type":28,"custom_id":"rgb","value":0}},
 {"component":{"type":21,"custom_id":"radio","value":null}},
 {"component":{"type":19,"custom_id":"files","values":["2","1"]}},
 {"component":{"type":22,"custom_id":"group","values":["yes"]}}
 ],"resolved":{"attachments":{"1":{"filename":"a"},"2":{"filename":"b"}}}});
    assert_eq!(interactions::answer(&data, "ok"), Some(&json!(false)));
    assert_eq!(interactions::answer(&data, "rgb"), Some(&json!(0)));
    assert_eq!(interactions::answer(&data, "radio"), Some(&Value::Null));
    assert_eq!(interactions::answer(&data, "group"), Some(&json!(["yes"])));
    assert_eq!(interactions::answer(&data, "missing"), None);
    assert_eq!(interactions::uploaded(&data, "files")[0]["filename"], "b");
}
#[test]
fn menus_gallery_and_premium() {
    let item = danger_action("delete", "Delete")
        .description("Remove it")
        .emoji("❌");
    let menu = overflow(vec![group(vec![item]).group_title("Actions")]);
    let card = message(vec![
        container(
            vec![
                collapsible(vec![
                    fold("Options", vec![section(vec![text("Item")], menu)]).expanded(true),
                ]),
                row(vec![emoji_button("wave", "👋", Style::Success)]),
                gallery(vec![
                    media("attachment://a.png").description("Alt").spoiler(true),
                ]),
            ],
            Some(0),
        )
        .component_id(1),
    ])
    .unwrap();
    assert_eq!(
        card["components"][0]["components"][0]["items"][0]["expanded"],
        true
    );
    assert!(message(vec![row(vec![premium("123").emoji("X")])]).is_err());
    assert!(message(vec![gallery(vec![json!({})])]).is_err());
    assert!(message(vec![separator(false).with("spacing", 3)]).is_err());
    assert!(message(vec![text("a").component_id(2), text("b").component_id(2)]).is_err());
}
#[test]
fn display_only_link_preview() {
    let html = embed_script(container(
        vec![
            section(
                vec![text("</script>")],
                thumbnail("https://example.org/a.png"),
            ),
            row(vec![link("https://example.org", "Read")]),
        ],
        None,
    ))
    .unwrap();
    assert_eq!(html.matches("</script>").count(), 1);
    assert!(html.contains(r"\u003c/script>"));
    assert!(
        component_embed(container(
            vec![row(vec![button("action", "Click", Style::Primary)])],
            None
        ))
        .is_err()
    );
    assert!(component_embed(container(vec![text(&"🟢".repeat(800))], None)).is_err());
    assert!(
        component_embed(container(
            vec![gallery(vec![media("https://example.org/a.png"); 6]); 2],
            None
        ))
        .is_err()
    );
}
#[test]
fn validates_recursive_limits() {
    assert!(message(vec![text("x"); 40]).is_ok());
    assert!(message(vec![container(vec![text("x"); 40], None)]).is_err());
    assert!(message(vec![text(&"a".repeat(3999)), text("xy")]).is_err());
    assert!(modal("form", "Fields", vec![text("A"); 6]).is_err());
    assert!(message(vec![row(vec![link("https://example.org", "Go"); 6])]).is_err())
}

#[test]
fn thumbnail_sizes_and_upload_filtering() {
    for (index, size) in [
        ThumbnailSize::LargeResponsive,
        ThumbnailSize::Large,
        ThumbnailSize::MediumResponsive,
        ThumbnailSize::Medium,
        ThumbnailSize::Small,
    ]
    .into_iter()
    .enumerate()
    {
        let thumb = thumbnail("https://example.org/icon.png").thumbnail_size(size);
        assert_eq!(thumb["size"], index);
        message(vec![section(vec![text("Server")], thumb)]).unwrap();
    }
    assert!(
        message(vec![section(
            vec![text("Server")],
            thumbnail("https://example.org/icon.png").with("size", 5)
        )])
        .is_err()
    );
    assert!(form(
        upload("evidence").file_types(&["image", "audio", "video", ".PDF"])
    ));
    assert!(!form(upload("evidence").file_types(&[".PDF", ".pdf"])));
    assert!(!form(upload("evidence").file_types(&["pdf"])));
    assert!(!form(upload("evidence").file_types(&["image"; 11])));
}
