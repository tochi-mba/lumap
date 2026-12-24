use super::*;

fn b64(bytes: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..=chunk.len() {
            out.push(A[((n >> (18 - 6 * i)) & 63) as usize] as char);
        }
        for _ in chunk.len()..3 {
            out.push('=');
        }
    }
    out
}

fn tiny_png() -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(2, 2, image::Rgba([9, 9, 9, 255]));
    let mut out = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    out
}

#[test]
fn a_picture_comes_with_its_words_after_it_is_read() {
    struct One(PathBuf, Vec<u8>);
    impl Files for One {
        fn len(&self, p: &Path) -> Option<u64> {
            (p == self.0).then_some(self.1.len() as u64)
        }
        fn read(&self, p: &Path) -> Option<Vec<u8>> {
            (p == self.0).then(|| self.1.clone())
        }
    }
    let path = PathBuf::from("made-up/picture.png");
    let files: Arc<dyn Files> = Arc::new(One(path.clone(), tiny_png()));
    let (tx, rx) = std::sync::mpsc::channel();
    let tx2 = tx.clone();
    wait_then(files.clone(), Some(path), move |p| {
        let _ = tx.send(p.map(|p| p.size()));
    });
    let wait = Duration::from_secs(10);
    assert_eq!(rx.recv_timeout(wait).unwrap(), Some((2, 2)));
    wait_then(files.clone(), Some("elsewhere.png".into()), move |p| {
        let _ = tx2.send(p.map(|p| p.size()));
    });
    assert_eq!(rx.recv_timeout(wait + wait).unwrap(), None, "words alone");
    let (tx, rx) = std::sync::mpsc::channel();
    wait_then(files, None, move |p| {
        let _ = tx.send(p.is_none());
    });
    assert!(rx.try_recv().unwrap(), "no picture: at once");
}

#[test]
fn a_toast_line_gives_the_app_its_title_and_the_rest() {
    let xml = "<toast launch=\"x\"><visual><binding template=\"ToastGeneric\">\
               <text hint-maxLines=\"1\">Sam &amp; Alex</text><text>Dinner at 8?\n See you</text>\
               <text placement=\"attribution\">via Phone</text><text/></binding></visual></toast>";
    let line = format!(
        "42\t{}\t{}",
        b64(b"Microsoft.YourPhone_8wekyb3d8bbwe!App"),
        b64(xml.as_bytes())
    );
    let t = read_line(&line).unwrap();
    assert_eq!(t.app, "YourPhone");
    assert_eq!(t.title, "Sam & Alex");
    assert_eq!(t.body, "Dinner at 8? See you  via Phone");
    assert_eq!(t.image, None);
}

#[test]
fn a_toast_with_a_picture_names_its_file() {
    let xml = "<toast><visual><binding template=\"ToastGeneric\">\
               <image placement=\"appLogoOverride\" src=\"ms-appx:///avatar.png\"/>\
               <text>Robin</text><text>look at this</text>\
               <image placement=\"hero\" src=\"file:///C:/Temp/made-up.gif\"/>\
               </binding></visual></toast>";
    let line = format!(
        "43\t{}\t{}",
        b64(b"Example.Phone_abcdefghij123!App"),
        b64(xml.as_bytes())
    );
    let t = read_line(&line).unwrap();
    assert_eq!(t.app_id, "Example.Phone_abcdefghij123!App");
    assert_eq!(t.image.as_deref(), Some("file:///C:/Temp/made-up.gif"));
    assert_eq!(t.title, "Robin");
}

#[test]
fn a_notification_as_long_as_a_book_is_cut_to_what_a_banner_can_show() {
    let book = "word ".repeat(20_000);
    let xml = format!(
        "<toast><visual><binding><text>{book}</text><text>{book}</text></binding></visual></toast>"
    );
    let line = format!("44\t{}\t{}", b64(b"Mail"), b64(xml.as_bytes()));
    let t = read_line(&line).unwrap();
    let n = Incoming::words(&t.app, &t.title, &t.body);
    assert!(
        n.title.chars().count() <= TITLE_CHARS + 3,
        "{}",
        n.title.len()
    );
    assert!(n.title.ends_with("..."));
    assert!(n.body.chars().count() <= BODY_CHARS + 3, "{}", n.body.len());
    // Sent by hand (OSC /notify, the phone remote): the wall's log keeps no more either.
    let mut l = Log::default();
    add(&mut l, &book, &book, &book, None);
    let kept = l.notices.back().unwrap();
    assert!(kept.app.chars().count() <= APP_CHARS + 3);
    assert!(kept.body.chars().count() <= BODY_CHARS + 3);
    // Short words are left as they are, and a cut never splits a character.
    assert_eq!(clip("  Hi  ", 10), "Hi");
    assert_eq!(clip("\u{e9}\u{e9}\u{e9}", 2), "\u{e9}\u{e9}...");
}

#[test]
fn odd_lines_and_empty_toasts_are_skipped() {
    assert_eq!(read_line("not a line"), None);
    assert_eq!(read_line("7\t%%%\tAAAA"), None);
    let empty = format!(
        "7\t{}\t{}",
        b64(b"Chrome"),
        b64(b"<toast><visual/></toast>")
    );
    assert_eq!(read_line(&empty), None);
}

#[test]
fn app_ids_become_short_names() {
    assert_eq!(
        app_name("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App"),
        "WindowsTerminal"
    );
    assert_eq!(
        app_name("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"),
        "Chrome"
    );
    assert_eq!(app_name("com.squirrel.Discord.Discord"), "Discord");
    assert_eq!(app_name("Microsoft.Office.OUTLOOK.EXE.15"), "OUTLOOK");
    assert_eq!(app_name(""), "");
}

#[test]
fn entities_and_spaces_are_cleaned() {
    assert_eq!(
        unescape("a &lt;b&gt; &#65;&#x42; &bogus; &"),
        "a <b> AB &bogus; &"
    );
    assert_eq!(unescape("  two\n\tlines  "), "two lines");
}

#[test]
fn the_log_keeps_the_newest_and_counts_on() {
    let mut l = Log::default();
    for i in 0..(KEEP + 5) {
        let pic = super::super::notice_pictures::decode(&tiny_png());
        add(&mut l, "App", &format!("n{i}"), "", pic);
    }
    assert_eq!(l.notices.len(), KEEP);
    let with = l.notices.iter().filter(|n| n.picture.is_some()).count();
    assert_eq!(with, KEEP_PICTURES, "only the newest keep their pictures");
    assert!(l.notices.back().unwrap().picture.is_some());
    assert_eq!(l.notices.back().map(|n| n.seq), Some((KEEP + 5) as u64));
    assert_eq!(l.notices.front().map(|n| n.title.as_str()), Some("n5"));
}

#[test]
fn the_inbox_keeps_the_newest_and_never_reaches_the_wall_by_itself() {
    let mut l = Log::default();
    for i in 0..(KEEP + 3) {
        push_inbox(&mut l, Incoming::words("App", &format!("n{i}"), ""));
    }
    assert_eq!(l.inbox.len(), KEEP);
    assert_eq!(l.inbox.front().map(|n| n.title.as_str()), Some("n3"));
    assert!(
        l.notices.is_empty(),
        "the editor decides what the wall shows"
    );
    assert_eq!(l.state, FeedState::Idle);
}

#[test]
fn a_fake_feed_hands_out_what_it_was_sent_once() {
    let fake = FakeFeed::new(FeedState::Unsupported);
    assert!(!fake.wanted());
    fake.want();
    assert!(fake.wanted());
    fake.send(Incoming::words(" Mail ", " Hi ", " there "));
    let got = fake.take();
    assert_eq!(got.len(), 1);
    assert_eq!((got[0].app.as_str(), got[0].title.as_str()), ("Mail", "Hi"));
    assert_eq!(got[0].body, "there");
    assert!(!got[0].by_hand);
    assert!(fake.take().is_empty());
    assert_eq!(fake.state(), FeedState::Unsupported);
    assert!(FeedState::Unsupported.says().contains("/notify"));
    assert!(FeedState::Failed.says().contains("would not start"));
    assert!(FeedState::Listening.says().contains("listening"));
    assert!(FeedState::Idle.says().contains("rule"));
}

#[test]
fn only_windows_has_a_reader_and_it_ends_with_lumap() {
    let (program, args) = System::Windows.notice_helper(4321, 0).unwrap();
    assert_eq!(program, "powershell");
    let script = args.last().unwrap();
    assert!(script.contains("Get-Process -Id 4321"), "{script}");
    assert!(script.contains("wpndatabase.db"));
    assert!(System::MacOs.notice_helper(1, 0).is_none());
    assert!(System::Other.notice_helper(1, 0).is_none());
    assert!(script.contains("WriteLine('beat ' + $last)"), "{script}");
}

#[test]
fn a_helper_that_is_back_soon_goes_on_where_it_was_and_a_late_one_with_what_is_new() {
    let start = Instant::now();
    let mut place = Place::default();
    assert_eq!(place.go_on_from(start), 0, "the first start: only new ones");
    // The beat tells the number before any notification came.
    place.note("beat 41", start);
    let soon = start + Duration::from_secs(4);
    assert_eq!(place.go_on_from(soon), 41);
    place.note("42\tQQ==\tQQ==", soon);
    place.note("half a li", soon);
    assert_eq!(place.go_on_from(soon), 42, "a broken line changes nothing");
    // Hours later the notifications of the hours between are old.
    assert_eq!(place.go_on_from(soon + Duration::from_hours(5)), 0);
    let (_, args) = System::Windows.notice_helper(1, 42).unwrap();
    assert!(args.last().unwrap().contains("$last = 42"));
    assert_eq!(read_line("beat 42"), None, "the beat is no notification");
}

#[test]
fn a_reader_that_died_never_says_it_is_listening() {
    let on = FeedState::Listening;
    assert_eq!(on.as_heard(Health::Well), FeedState::Listening);
    assert_eq!(on.as_heard(Health::Idle), FeedState::Listening);
    for (health, words) in [
        (Health::Returning, "starting it again"),
        (Health::Missing, "keeps stopping"),
    ] {
        let says = on.as_heard(health).says();
        assert!(
            says.contains(words) && !says.contains("listening"),
            "{says}"
        );
    }
    assert_eq!(
        FeedState::Unsupported.as_heard(Health::Missing),
        FeedState::Unsupported
    );
}

#[test]
fn a_reader_that_died_never_says_it_is_listening() {
    let on = FeedState::Listening;
    assert_eq!(on.as_heard(Health::Well), FeedState::Listening);
    assert_eq!(on.as_heard(Health::Idle), FeedState::Listening);
    for (health, words) in [
        (Health::Returning, "starting it again"),
        (Health::Missing, "keeps stopping"),
    ] {
        let says = on.as_heard(health).says();
        assert!(
            says.contains(words) && !says.contains("listening"),
            "{says}"
        );
    }
    assert_eq!(
        FeedState::Unsupported.as_heard(Health::Missing),
        FeedState::Unsupported
    );
}
