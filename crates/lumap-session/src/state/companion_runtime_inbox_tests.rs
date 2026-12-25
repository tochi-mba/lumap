//! A streamed companion answer is one private note, written into as it grows, never one note
//! a frame (the inbox keeps 48: a long answer used to push every older note out).

use super::*;
use lumap_core::companion::CompanionCommand;
use lumap_core::project::demo_project;

fn say(e: &mut Editor, text: &str) {
    e.apply_companion_command(CompanionCommand::Say {
        text: text.into(),
        mood: None,
        duration: Some(30.0),
        speak: Some(false),
    });
}

/// Streams `answer` the way the editor does each frame, then files the finished reply.
fn stream_answer(e: &mut Editor, answer: &str) {
    let words: Vec<&str> = answer.split(' ').collect();
    for n in 1..=words.len() {
        e.file_next_companion_reply(ReplyNote::Streaming);
        say(e, &words[..n].join(" "));
    }
    e.file_next_companion_reply(ReplyNote::Final);
    say(e, answer);
}

#[test]
fn a_streamed_answer_is_one_note_updated_in_place() {
    let mut e = Editor::new(demo_project(), None);
    e.project.companion.enabled = true;
    e.set_keep_personal_on_phone(true);
    e.clear_private_phone_inbox();
    say(&mut e, "An older reply.");
    let answer = "The globe is on surface two now and it turns slowly to the left.";
    stream_answer(&mut e, answer);
    let inbox = e.private_phone_inbox();
    assert_eq!(inbox.len(), 2, "{inbox:?}");
    assert_eq!(inbox[0].body, answer);
    assert_eq!(inbox[1].body, "An older reply.");

    // The next answer is a note of its own, and so is a reply nobody streamed.
    stream_answer(&mut e, "Done.");
    say(&mut e, "A reply from an outside AI.");
    let bodies: Vec<String> = e
        .private_phone_inbox()
        .into_iter()
        .map(|n| n.body)
        .collect();
    assert_eq!(
        bodies,
        vec![
            "A reply from an outside AI.".to_string(),
            "Done.".into(),
            answer.into(),
            "An older reply.".into(),
        ]
    );
}

#[test]
fn a_stopped_answer_closes_its_note() {
    let mut e = Editor::new(demo_project(), None);
    e.project.companion.enabled = true;
    e.set_keep_personal_on_phone(true);
    e.clear_private_phone_inbox();
    e.file_next_companion_reply(ReplyNote::Streaming);
    say(&mut e, "I was saying");
    e.close_companion_reply_note();
    e.file_next_companion_reply(ReplyNote::Streaming);
    say(&mut e, "A new answer");
    let bodies: Vec<String> = e
        .private_phone_inbox()
        .into_iter()
        .map(|n| n.body)
        .collect();
    assert_eq!(
        bodies,
        vec!["A new answer".to_string(), "I was saying".into()]
    );
}
