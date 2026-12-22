use cordforge::{Http, components::*, interactions::reply};
use std::{hint::black_box, time::Instant};
fn measure<T>(name: &str, n: u32, mut job: impl FnMut() -> T) {
    let mut times = vec![];
    for _ in 0..11 {
        let now = Instant::now();
        for _ in 0..n {
            black_box(job());
        }
        times.push(now.elapsed().as_nanos() / n as u128)
    }
    times.sort();
    println!("{name}: {} ns/op", times[5])
}
fn main() {
    if cfg!(debug_assertions) {
        return;
    }
    let h = Http::bot("test").unwrap();
    measure("route", 150000, || {
        h.get_message(
            black_box("123456789012345678"),
            black_box("987654321012345678"),
        )
    });
    measure("card", 15000, || {
        reply(
            message(vec![container(
                vec![
                    text(black_box("## Hello")),
                    separator(false),
                    row(vec![
                        button("ok", "Okay", Style::Primary),
                        button("no", "Cancel", Style::Secondary),
                    ]),
                ],
                Some(0xffcc00),
            )])
            .unwrap(),
            true,
        )
    });
}
