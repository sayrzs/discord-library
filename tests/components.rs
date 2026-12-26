use cordforge::{components::*, interactions::*, *};
#[test]
fn all_message_types() {
    let payload = message(vec![
        container(
            vec![
                section(
                    vec![text("Hello")],
                    thumbnail("https://example.org/image.png"),
                ),
                separator(true),
                gallery(vec![media("attachment://a.png")]),
                file("data.csv"),
                collapsible(vec![fold("More", vec![text("Hi")])]),
                row(vec![
                    button("a", "A", Style::Success),
                    link("https://example.org", "web"),
                    premium("123"),
                    overflow(vec![group(vec![
                        action("b", "B"),
                        action_link("https://example.org", "link"),
                    ])]),
                ]),
                row(vec![string_select("c", vec![option("Red", "r")])]),
            ],
            Some(0xff00ff),
        ),
        row(vec![select("u", Select::User)]),
        row(vec![select("r", Select::Role)]),
        row(vec![select("m", Select::Mentionable)]),
        row(vec![select("ch", Select::Channel)]),
    ])
    .unwrap();
    assert_eq!(payload["flags"], 32768);
    assert_eq!(reply(payload, true)["data"]["flags"], 32832);
}
#[test]
fn all_modal_types() {
    let opts = vec![option("One", "1"), option("Two", "2")];
    let fields = vec![
        input("a", true),
        upload("b"),
        radio("c", opts.clone()),
        checkboxes("d", opts),
        checkbox("e", false),
        color_picker("f"),
        select("g", Select::User),
    ];
    for item in fields {
        assert_eq!(
            modal("form", "Test", vec![text("Hello"), label("Pick", item)]).unwrap()["type"],
            9
        )
    }
}
#[test]
fn rejection_cases() {
    for children in [
        vec![],
        vec![text("x"); 41],
        vec![text(&"a".repeat(4001))],
        vec![container(vec![text("x")], Some(0x1000000))],
        vec![row(vec![button("a", "A", Style::Danger); 2])],
        vec![row(vec![
            select("s", Select::Role),
            button("a", "A", Style::Primary),
        ])],
        vec![label("Name", input("name", false))],
        vec![section(vec![], text("bad"))],
        vec![row(vec![overflow(vec![group(vec![action("a", "A"); 9])])])],
    ] {
        assert!(message(children).is_err())
    }
    assert!(modal("id", "test", vec![color_picker("bad")]).is_err());
}
#[test]
fn submission() {
    let data = json!({"components":[{"type":18,"component":{"custom_id":"x","value":false}}]});
    assert_eq!(submitted(&data, "x").unwrap()["value"], false);
    assert!(submitted(&data, "absent").is_none())
}
#[cfg(feature = "models")]
#[test]
fn model_roundtrip() {
    let user: models::UserResponse =
        serde_json::from_value(json!({"id":"123","username":"foo","future":1})).unwrap();
    assert_eq!(user.username.as_deref(), Some("foo"));
    assert_eq!(json!(user)["future"], 1)
}
#[test]
fn routes_unique() {
    let names = ROUTES
        .iter()
        .map(|r| r.0)
        .collect::<std::collections::HashSet<_>>();
    assert_eq!(names.len(), ROUTES.len());
    assert!(names.contains("create_message"))
}

#[test]
fn preview_menus_only_allow_links_even_inside_folds() {
    fn preview(item: Value) -> Result<String> {
        let menu = overflow(vec![group(vec![item])]);
        let section = section(vec![text("Open a page")], menu);
        let details = collapsible(vec![fold("Links", vec![section])]);
        component_embed(container(vec![details], None))
    }
    let link = action_link("https://example.org/help", "Help").description("Read more");
    assert!(preview(link.clone()).is_ok());
    let mut invalid = link;
    invalid["extra"] = json!(1);
    assert!(preview(invalid).is_err());
    assert!(preview(action("open", "Open")).is_err());
    assert!(preview(action_link("attachment://private", "File")).is_err());
    let hidden = collapsible(vec![fold("Files", vec![file("private")])]);
    assert!(component_embed(container(vec![hidden], None)).is_err());
}

#[test]
fn preview_gallery_limit_includes_folds() {
    let image = media("https://example.org/photo.png");
    let photos = gallery(vec![image.clone(); 10]);
    let extra = fold("More", vec![gallery(vec![image])]);
    let card = container(vec![photos, collapsible(vec![extra])], None);
    assert!(component_embed(card).is_err());
}
