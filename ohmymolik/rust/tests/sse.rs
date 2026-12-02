use oh_my_molik::sse::{Decoder, Error, Event};

#[test]
fn every_chunk_boundary_preserves_unicode_and_crlf() {
    let input = "\u{feff}: comment\r\nevent: update\r\ndata: cáo 🦊\r\ndata: second\r\n\r\ndata: [DONE]\n\n".as_bytes();
    let expected = vec![
        Event {
            event: "update".into(),
            data: "cáo 🦊\nsecond".into(),
        },
        Event {
            event: "message".into(),
            data: "[DONE]".into(),
        },
    ];
    for chunk in 1..=input.len() {
        let mut d = Decoder::new(128, 128).unwrap();
        let mut out = Vec::new();
        for part in input.chunks(chunk) {
            out.extend(d.push(part).unwrap());
        }
        d.finish().unwrap();
        assert_eq!(out, expected, "chunk size {chunk}");
        assert!(matches!(d.push(b"x"), Err((_, Error::Closed))));
    }
}

#[test]
fn event_framing_supports_cr_and_empty_data() {
    let mut d = Decoder::new(100, 100).unwrap();
    assert_eq!(
        d.push(b"event: hello\rdata\r\revent: ignored\r\rdata: x\r\r")
            .unwrap(),
        vec![
            Event {
                event: "hello".into(),
                data: "".into()
            },
            Event {
                event: "message".into(),
                data: "x".into()
            }
        ]
    );
}

#[test]
fn incomplete_event_is_not_dispatched() {
    let mut d = Decoder::new(30, 30).unwrap();
    assert!(d.push(b"data: partial\n").unwrap().is_empty());
    d.finish().unwrap();
}

#[test]
fn malformed_and_oversized_streams_are_poisoned() {
    assert!(matches!(Decoder::new(0, 1), Err(Error::InvalidLimits)));
    let mut d = Decoder::new(3, 20).unwrap();
    assert!(matches!(d.push(b"1234"), Err((_, Error::LineTooLong))));
    assert!(matches!(d.push(b"\n"), Err((_, Error::Closed))));
    let mut d = Decoder::new(100, 3).unwrap();
    assert!(matches!(
        d.push(b"data: abc\n"),
        Err((_, Error::EventTooLarge))
    ));
    let mut d = Decoder::new(100, 100).unwrap();
    assert!(matches!(
        d.push(b"data: \xff\n"),
        Err((_, Error::InvalidUtf8))
    ));
    assert_eq!(d.finish(), Err(Error::Closed));
    let mut d = Decoder::new(100, 100).unwrap();
    d.push(b"data: \xf0\x9f").unwrap();
    assert_eq!(d.finish(), Err(Error::InvalidUtf8));
}

#[test]
fn push_keeps_completed_prefix_on_mid_chunk_error() {
    use oh_my_molik::sse::{Decoder, Error, Event};

    let mut decoder = Decoder::new(100, 100).unwrap();
    let (events, error) = decoder
        .push(b"data: first\n\ndata: \xff\n\ndata: after\n\n")
        .unwrap_err();
    assert_eq!(error, Error::InvalidUtf8);
    assert_eq!(
        events,
        vec![Event {
            event: "message".into(),
            data: "first".into()
        }]
    );
    assert!(matches!(
        decoder.push(b"data: x\n\n"),
        Err((empty, Error::Closed)) if empty.is_empty()
    ));

    let mut decoder = Decoder::new(100, 4).unwrap();
    let (events, error) = decoder.push(b"data: abc\n\ndata: toolong\n\n").unwrap_err();
    assert_eq!(error, Error::EventTooLarge);
    assert_eq!(
        events,
        vec![Event {
            event: "message".into(),
            data: "abc".into()
        }]
    );
}

#[test]
fn preserves_completed_prefix_when_a_later_line_is_invalid() {
    use oh_my_molik::sse::{Decoder, Error, Event};
    let mut decoder = Decoder::new(100, 100).unwrap();
    let mut events = Vec::new();
    assert_eq!(
        decoder.push_into(b"data: first\n\ndata: \xff\n", &mut events),
        Err(Error::InvalidUtf8)
    );
    assert_eq!(
        events,
        vec![Event {
            event: "message".into(),
            data: "first".into()
        }]
    );
    assert_eq!(
        decoder.push_into(b"data: later\n\n", &mut events),
        Err(Error::Closed)
    );
    assert_eq!(events.len(), 1);
}
