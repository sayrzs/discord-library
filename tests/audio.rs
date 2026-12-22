#![cfg(feature = "voice")]
use cordforge::voice::songbird::{
    Config,
    input::{File, Input},
};

#[tokio::test]
async fn songbird_can_play_the_bundled_wav() {
    let config = Config::default();
    let input: Input = File::new(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/chime.wav")).into();
    let playable = input
        .make_playable_async(config.codec_registry, config.format_registry)
        .await
        .expect("Songbird must have a WAV reader and PCM decoder");
    assert!(playable.is_playable());
}
