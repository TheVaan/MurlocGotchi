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
fn a_put_line_without_a_readable_size_is_a_bad_line_and_no_data_is_expected() {
    for line in ["PUT bg/a0d.mgi", "PUT bg/a0d.mgi -1", "PUT bg/a0d.mgi 5 6", "PUT  bg/a0d.mgi 5", "PUT bg/a0d.mgi 99999999999", "PUT bg/a0d.mgi 5x"] {
        let mut bytes = alloc::format!("{line}\n").into_bytes();
        bytes.extend(b"DONE\n"); // would be taken as data if the bad PUT had been accepted
        assert_eq!(run(&bytes, &[3]), vec![Seen::Bad, Seen::Done], "{line}");
    }
}

/// A transfer file as the senders put it on the wire: the header line, the data, the CRC.
fn wire(header: &str, data: &[u8]) -> Vec<u8> {
    let mut v = alloc::format!("{header}\n").into_bytes();
    v.extend_from_slice(data);
    v.extend_from_slice(&crc32_update(0, data).to_le_bytes());
    v
}

#[test]
fn a_rejected_put_swallows_its_data_and_gives_exactly_one_error() {
    // The case of the review: a name that is too long, and a content that looks like commands. Both senders
    // send the header, the data and the CRC in one go and read the answer afterwards.
    let content = b"DONE\nPUT bg/a.mgi 0\n";
    assert_eq!(content.len(), 20);
    for header in ["PUT bg/TOOLONGNAME.mgi 20", "PUT bg/toolongname.mgi 20", "PUT ../x.mgi 20", "PUT bg/A0D.mgi 20", "PUT other/a0d.mgi 20", "PUT bg/a0d.mgif 20"] {
        let mut bytes = wire(header, content);
        bytes.extend(b"DONE\n"); // the real one that follows
        for pieces in [&[1usize][..], &[3, 7], &[64], &[1000]] {
            assert_eq!(run(&bytes, pieces), vec![Seen::Bad, Seen::Done], "{header} in pieces of {pieces:?}");
        }
    }
    // no data at all: the four bytes of the CRC are still swallowed
    let mut bytes = wire("PUT bg/TOOLONGNAME.mgi 0", b"");
    bytes.extend(b"DONE\n");
    assert_eq!(run(&bytes, &[2]), vec![Seen::Bad, Seen::Done]);
}

#[test]
fn a_file_that_is_too_big_but_not_absurd_is_swallowed_too() {
    let data = vec![b'D'; MAX_FILE as usize + 1];
    let mut bytes = wire(&alloc::format!("PUT bg/a0d.mgi {}", data.len()), &data);
    bytes.extend(b"DONE\n");
    assert_eq!(run(&bytes, &[4096]), vec![Seen::Bad, Seen::Done]);
}

#[test]
fn an_absurd_size_does_not_make_the_parser_deaf() {
    // up to MAX_DISCARD the data is swallowed (the parser is "in a file"), beyond that it is a plain bad line
    let mut p = Parser::new();
    let header = alloc::format!("PUT bg/toolongname.mgi {MAX_DISCARD}\n");
    assert_eq!(p.feed(header.as_bytes()), (header.len(), None));
    assert!(p.in_file());
    let mut p = Parser::new();
    let header = alloc::format!("PUT bg/toolongname.mgi {}\n", MAX_DISCARD + 1);
    assert_eq!(p.feed(header.as_bytes()), (header.len(), Some(Event::BadLine)));
    assert!(!p.in_file());
    for size in [MAX_DISCARD + 1, u32::MAX, 4_000_000_000] {
        let bytes = alloc::format!("PUT bg/a0d.mgi {size}\nDONE\n").into_bytes();
        assert_eq!(run(&bytes, &[5]), vec![Seen::Bad, Seen::Done], "{size}");
    }
}

#[test]
fn a_put_line_that_is_too_long_is_swallowed_with_its_data_when_the_size_can_be_read() {
    let mut header = alloc::string::String::from("PUT bg/");
    header.push_str(&"a".repeat(100));
    header.push_str(".mgi 20");
    let mut bytes = wire(&header, b"DONE\nPUT bg/a.mgi 0\n");
    bytes.extend(b"DONE\n");
    assert_eq!(run(&bytes, &[10]), vec![Seen::Bad, Seen::Done]);
    // the size is not at the end, or not a number: only a bad line, and the rest is read as lines (as before)
    for tail in [" 20 x", " x20", "", " 123456789012"] {
        let line = alloc::format!("PUT bg/{}.mgi{tail}\nDONE\n", "a".repeat(100));
        assert_eq!(run(line.as_bytes(), &[10]), vec![Seen::Bad, Seen::Done], "{tail:?}");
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

/// The bit by bit CRC-32 that the board used until the table version replaced it (the reference).
fn crc32_bitwise(crc: u32, data: &[u8]) -> u32 {
    let mut c = !crc;
    for &b in data {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
        }
    }
    !c
}

#[test]
fn the_table_crc_gives_the_same_results_as_the_bit_by_bit_one_on_random_data() {
    // a small generator (xorshift), so no crate is needed and the data is the same on every run
    let mut state = 0x2545_F491_4F6C_DD1Du64;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for round in 0..300 {
        let len = if round < 10 { round } else { (next() % 5000) as usize };
        let data: Vec<u8> = (0..len).map(|_| next() as u8).collect();
        assert_eq!(crc32_update(0, &data), crc32_bitwise(0, &data), "{len} bytes");
        // in pieces, starting from a crc that is not 0
        let start = next() as u32;
        let cut = if len == 0 { 0 } else { (next() as usize) % len };
        let (a, b) = data.split_at(cut);
        assert_eq!(crc32_update(crc32_update(start, a), b), crc32_bitwise(crc32_bitwise(start, a), b), "{len} bytes cut at {cut}");
    }
    for byte in 0..=255u8 {
        assert_eq!(crc32_update(0, &[byte]), crc32_bitwise(0, &[byte]), "the single byte {byte}");
    }
    assert_eq!(crc32_update(0, &[0u8; 100_000]), crc32_bitwise(0, &[0u8; 100_000]));
    assert_eq!(crc32_update(0, &vec![0xFFu8; 100_000]), crc32_bitwise(0, &vec![0xFFu8; 100_000]));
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
