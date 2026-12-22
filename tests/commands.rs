use cordforge::{
    bot::{Bot, Context},
    commands::{Argument, Command, Kind::*},
    gateway::Event,
    json,
};
#[test]
fn ordered_nested_options() {
    let arg = Argument::new(String, "query", "Search term")
        .required()
        .autocomplete();
    let cmd = Command::slash("tools", "Tools")
        .permissions(8)
        .option(
            Argument::new(Group, "ticket", "Tickets").option(
                Argument::new(Subcommand, "search", "Find tickets")
                    .option(Argument::new(Integer, "limit", "Results").choice("Ten", 10))
                    .option(arg),
            ),
        )
        .build()
        .unwrap();
    assert_eq!(cmd["default_member_permissions"], "8");
    let options = &cmd["options"][0]["options"][0]["options"];
    assert_eq!(options[0]["name"], "query");
    assert_eq!(options[1]["choices"][0]["value"], 10);
    let ctx = Context {
        http: Bot::new("fake").unwrap().http().clone(),
        event: Event {
            name: "INTERACTION_CREATE".into(),
            data: json!({"type":4,"data":{"options":[{"name":"ticket","type":2,"options":[{"name":"search","type":1,"options":[{"name":"query","type":3,"value":"abc","focused":true}]}]}]}}),
            sequence: 1,
            shard: 0,
        },
    };
    assert_eq!(ctx.subcommand(), Some("search"));
    assert_eq!(ctx.focused(), Some(("query", &json!("abc"))));
    assert_eq!(ctx.option("query"), Some(&json!("abc")));
}
#[test]
fn invalid_options() {
    for arg in [
        Argument::new(Group, "empty", "Empty"),
        Argument::new(Subcommand, "nested", "Nested")
            .option(Argument::new(Subcommand, "child", "Child")),
        Argument::new(Integer, "limit", "Results").choice("Bad", "1"),
        Argument::new(String, "query", "Term")
            .autocomplete()
            .choice("A", "a"),
        Argument::new(User, "target", "Target").channel_types(&[0]),
    ] {
        assert!(Command::slash("test", "Test").option(arg).build().is_err());
    }
}
#[test]
fn separate_menu_definitions() {
    let mut bot = Bot::new("fake").unwrap();
    for cmd in [
        Command::user("Inspect"),
        Command::message("Inspect"),
        Command::user("Inspect"),
    ] {
        bot = bot.application(cmd, |_| async { Ok(()) }).unwrap();
    }
    assert_eq!(bot.definitions().len(), 2);
    assert_ne!(bot.definitions()[0]["type"], bot.definitions()[1]["type"]);
}
