use super::*;
use alloc::vec;

/// What a transfer looked like to the firmware: the events with the data put together.
#[derive(Debug, PartialEq, Eq)]
enum Seen {
    Hello(u32, u32),
    Put(String, u32),
    File(Vec<u8>, bool),
    Done,
    Abort,
    Console(String),
    Bad,
}

/// Feed `bytes` in pieces of the given sizes (repeating) and collect what happened.
fn run(bytes: &[u8], pieces: &[usize]) -> Vec<Seen> {
    let mut p = Parser::new();
    let mut seen = Vec::new();
    let mut file = Vec::new();
    let (mut at, mut k) = (0, 0);
    while at < bytes.len() {
        let end = (at + pieces[k % pieces.len()]).min(bytes.len());
        k += 1;
        let chunk = &bytes[at..end];
        at = end;
        let mut rest = chunk;
        while !rest.is_empty() {
            let (used, event) = p.feed(rest);
            if let Some(e) = event {
                match e {
                    Event::Hello { files, bytes } => seen.push(Seen::Hello(files, bytes)),
                    Event::Put { path, size } => {
                        file.clear();
                        seen.push(Seen::Put(path, size));
                    }
                    Event::Data(r) => file.extend_from_slice(&rest[r]),
                    Event::End { crc_ok } => seen.push(Seen::File(core::mem::take(&mut file), crc_ok)),
                    Event::Done => seen.push(Seen::Done),
                    Event::Abort => seen.push(Seen::Abort),
                    Event::Console(line) => seen.push(Seen::Console(line)),
                    Event::BadLine => seen.push(Seen::Bad),
                }
            }
            rest = &rest[used..];
        }
    }
    seen
}

fn put(path: &str, data: &[u8]) -> Vec<u8> {
    let mut v = alloc::format!("PUT {path} {}\n", data.len()).into_bytes();
    v.extend_from_slice(data);
    v.extend_from_slice(&crc32_update(0, data).to_le_bytes());
    v
}

fn session() -> (Vec<u8>, Vec<Seen>) {
    let a: Vec<u8> = (0..1000u32).map(|i| (i * 7 + 3) as u8).collect();
    let b: Vec<u8> = vec![0xFF; 70];
    let mut bytes = b"MGXFER1 3 1070\n".to_vec();
    bytes.extend(put("bg/a0d.mgi", &a));
    bytes.extend(put("spr/b0idle.mgi", &b));
    bytes.extend(put("icons/heart.mgi", &[]));
    bytes.extend(b"DONE\n");
    let want = vec![
        Seen::Hello(3, 1070),
        Seen::Put("bg/a0d.mgi".into(), 1000),
        Seen::File(a, true),
        Seen::Put("spr/b0idle.mgi".into(), 70),
        Seen::File(b, true),
        Seen::Put("icons/heart.mgi".into(), 0),
        Seen::File(vec![], true),
        Seen::Done,
    ];
    (bytes, want)
}

#[test]
fn a_whole_transfer_in_one_piece_is_understood() {
    let (bytes, want) = session();
    assert_eq!(run(&bytes, &[bytes.len()]), want);
}

#[test]
fn the_same_transfer_cut_into_pieces_of_any_size_gives_the_same_events() {
    let (bytes, want) = session();
    for pieces in [&[1usize][..], &[2], &[3, 5, 7], &[63, 64, 65], &[64], &[1, 1, 100], &[500], &[1023, 2, 1]] {
        assert_eq!(run(&bytes, pieces), want, "pieces {pieces:?}");
    }
}

#[test]
fn a_wrong_crc_is_reported_for_that_file_only() {
    let mut bytes = put("bg/a0d.mgi", b"hello");
    let n = bytes.len();
    bytes[n - 1] ^= 0x01; // damage the CRC
    bytes.extend(put("bg/a1d.mgi", b"world"));
    let seen = run(&bytes, &[7]);
    assert_eq!(
        seen,
        vec![
            Seen::Put("bg/a0d.mgi".into(), 5),
            Seen::File(b"hello".to_vec(), false),
            Seen::Put("bg/a1d.mgi".into(), 5),
            Seen::File(b"world".to_vec(), true),
        ]
    );
}

#[test]
fn damaged_data_gives_a_wrong_crc() {
    let mut bytes = put("snd/tap.mgs", &[1, 2, 3, 4, 5, 6]);
    let at = bytes.iter().position(|&b| b == b'\n').unwrap() + 3;
    bytes[at] ^= 0x10;
    assert!(matches!(run(&bytes, &[4]).last(), Some(Seen::File(_, false))));
}

#[test]
fn only_plain_lowercase_83_names_in_the_known_folders_are_accepted() {
    for good in ["bg/a0d.mgi", "spr/b0hatch.mgi", "icons/nenergy.mgi", "snd/menu.mgs", "font/default.mgf", "spr/egg1.mgi", "snd/a_b.mgs"] {
        assert!(valid_path(good), "{good}");
    }
    for bad in [
        "", "a0d.mgi", "/bg/a0d.mgi", "bg/../a0d.mgi", "../bg/a0d.mgi", "bg/a0d.MGI", "BG/a0d.mgi", "bg/A0D.mgi", "other/a0d.mgi", "bg/sub/a0d.mgi", "bg/", "bg/.mgi",
        "bg/a0d", "bg/toolongname.mgi", "bg/a0d.mgif", "bg/a b.mgi", "bg/a-b.mgi", "bg\\a0d.mgi", "bg/a0d.", "bg/a.b.mgi", "bg//a0d.mgi", "bg/\u{e4}.mgi",
    ] {
        assert!(!valid_path(bad), "{bad:?}");
    }
}

#[test]
fn a_bad_path_or_size_is_a_bad_line_and_no_data_is_expected() {
    for line in ["PUT ../x.mgi 5", "PUT bg/a0d.mgi", "PUT bg/a0d.mgi -1", "PUT bg/a0d.mgi 4194305", "PUT bg/a0d.mgi 5 6", "PUT bg/A0D.mgi 5", "PUT  bg/a0d.mgi 5"] {
        let mut bytes = alloc::format!("{line}\n").into_bytes();
        bytes.extend(b"DONE\n"); // would be taken as data if the bad PUT had been accepted
        assert_eq!(run(&bytes, &[3]), vec![Seen::Bad, Seen::Done], "{line}");
    }
}

#[test]
fn the_hello_needs_sensible_numbers() {
    assert_eq!(run(b"MGXFER1 69 6600000\n", &[5]), vec![Seen::Hello(69, 6_600_000)]);
    for line in ["MGXFER1", "MGXFER1 1", "MGXFER1 a b", "MGXFER1 1001 5", "MGXFER1 5 67108865", "MGXFER1 1 2 3", "MGXFER2 1 2", "Mgxfer1 1 2", "MGXFER1 99999999999 1"] {
        assert_eq!(run(alloc::format!("{line}\n").as_bytes(), &[4]), vec![Seen::Bad], "{line}");
    }
}

#[test]
fn garbage_before_the_first_command_does_not_get_in_the_way() {
    let mut bytes = b"\x00\xff\x1b[0mI (123) some log line\r\nBoot: ESP-IDF\n".to_vec();
    bytes.extend(b"MGXFER1 1 5\r\n"); // a line break with \r is fine
    bytes.extend(put("bg/a0d.mgi", b"hello"));
    let seen = run(&bytes, &[6]);
    assert_eq!(seen.iter().filter(|s| **s == Seen::Bad).count(), 2);
    assert_eq!(&seen[2..], &[Seen::Hello(1, 5), Seen::Put("bg/a0d.mgi".into(), 5), Seen::File(b"hello".to_vec(), true)]);
}

#[test]
fn a_line_that_is_too_long_is_one_bad_line_and_the_next_one_works() {
    let mut bytes = vec![b'a'; 300];
    bytes.push(b'\n');
    bytes.extend(b"DONE\n");
    assert_eq!(run(&bytes, &[50]), vec![Seen::Bad, Seen::Done]);
    // exactly the longest allowed line is looked at (and is no command here)
    let mut bytes = vec![b'A'; MAX_LINE];
    bytes.push(b'\n');
    assert_eq!(run(&bytes, &[MAX_LINE + 1]), vec![Seen::Bad]);
    // the longest line of lowercase text is a console line
    let mut bytes = vec![b'a'; MAX_LINE];
    bytes.push(b'\n');
    assert_eq!(run(&bytes, &[MAX_LINE + 1]), vec![Seen::Console("a".repeat(MAX_LINE))]);
}

#[test]
fn abort_and_done_work_and_unknown_commands_are_bad_lines() {
    assert_eq!(run(b"ABORT\nDONE\nDONE now\nWHAT\n\n", &[2]), vec![Seen::Abort, Seen::Done, Seen::Bad, Seen::Bad, Seen::Bad]);
}

#[test]
fn every_byte_value_is_fine_as_file_data() {
    let data: Vec<u8> = (0..=255u8).chain((0..=255u8).rev()).collect();
    let mut bytes = put("snd/menu.mgs", &data);
    bytes.extend(b"DONE\n");
    assert_eq!(run(&bytes, &[9]), vec![Seen::Put("snd/menu.mgs".into(), 512), Seen::File(data, true), Seen::Done]);
}

#[test]
fn the_crc_is_the_one_the_save_format_uses_and_can_be_computed_in_pieces() {
    let data: Vec<u8> = (0..5000u32).map(|i| (i * i) as u8).collect();
    assert_eq!(crc32_update(0, &data), murlocgotchi_core::save::crc32(&data));
    let (a, b) = data.split_at(1234);
    assert_eq!(crc32_update(crc32_update(0, a), b), murlocgotchi_core::save::crc32(&data));
    assert_eq!(crc32_update(0, b"123456789"), 0xCBF4_3926); // the standard check value
}

#[test]
fn the_parser_reports_its_crc_and_whether_it_is_inside_a_file() {
    let mut p = Parser::new();
    let bytes = put("bg/a0d.mgi", b"abc");
    let mut at = 0;
    let mut in_file_seen = false;
    while at < bytes.len() {
        let (used, event) = p.feed(&bytes[at..]);
        at += used;
        in_file_seen |= p.in_file();
        if matches!(event, Some(Event::End { .. })) {
            assert!(!p.in_file());
            assert_eq!(p.crc(), crc32_update(0, b"abc"));
        }
    }
    assert!(in_file_seen);
}

#[test]
fn a_lowercase_text_line_is_for_the_console_and_does_not_disturb_a_transfer() {
    let mut bytes = b"level 5\r\n".to_vec();
    bytes.extend_from_slice(b"MGXFER1 1 3\n");
    bytes.extend_from_slice(&put("bg/a0d.mgi", b"abc"));
    bytes.extend_from_slice(b"xp 500\nDONE\n");
    for pieces in [&[1usize][..], &[7], &[100]] {
        assert_eq!(
            run(&bytes, pieces),
            vec![
                Seen::Console(String::from("level 5")),
                Seen::Hello(1, 3),
                Seen::Put(String::from("bg/a0d.mgi"), 3),
                Seen::File(b"abc".to_vec(), true),
                Seen::Console(String::from("xp 500")),
                Seen::Done,
            ],
            "{pieces:?}"
        );
    }
}

#[test]
fn only_plain_lowercase_text_counts_as_a_console_line() {
    // capitals are the protocol (unknown ones are bad lines), control bytes and a leading digit are noise
    assert_eq!(run(b"WHAT is this\n", &[4]), vec![Seen::Bad]);
    assert_eq!(run(b"5 is a digit\n", &[4]), vec![Seen::Bad]);
    assert_eq!(run(b"level \x01\n", &[4]), vec![Seen::Bad]);
    assert_eq!(run(&[b'l', 0xC3, 0xA4, 10], &[4]), vec![Seen::Bad]);
    assert_eq!(run(b"help  \n", &[4]), vec![Seen::Console(String::from("help"))]);
}
