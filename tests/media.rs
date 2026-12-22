#![cfg(feature = "media")]
use cordforge::media::{
    core::{
        formats::{TrackType, probe::Hint},
        io::MediaSourceStream,
    },
    default::get_probe,
};

#[test]
fn standalone_media_detects_audio_track() {
    let file =
        std::fs::File::open(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/chime.wav")).unwrap();
    let stream = MediaSourceStream::new(Box::new(file), Default::default());
    let reader = get_probe()
        .probe(&Hint::new(), stream, Default::default(), Default::default())
        .unwrap();
    assert!(reader.default_track(TrackType::Audio).is_some());
}
