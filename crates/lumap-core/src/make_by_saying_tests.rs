use super::*;

const FIREFLIES_TOML: &str = r#"
form = 1
id = "purple-fireflies"
name = "Purple fireflies"
kind = "room_effect"
version = 1

[recipe]
[[recipe.blocks]]
what = "fireflies"
where = "from a hand"
how = "follows"
when = "on the beat"
colour = "purple"
speed = 1.0
intensity = 0.8
glow = 0.7
"#;

const FOX_MASK_TOML: &str = r#"
form = 1
id = "glowing-fox"
name = "Fox mask"
kind = "mask"
version = 1
"#;

const SHADER_TOML: &str = r#"
form = 1
id = "wave-shader"
name = "Wave shader"
kind = "look"
version = 1

[recipe]
shader = "fn shade(uv) { vec3(0.1, 0.2, 0.5) }"
"#;

fn allowed_perms() -> MakerPermissions {
    MakerPermissions {
        may_make_things: true,
        may_write_shaders: false,
        voice_yes_allowed: true,
    }
}

#[test]
fn canned_block_recipe_previews_keeps_for_human_and_promotes_to_blocks() {
    let mut session = SaySession::new(MadeKind::RoomEffect, allowed_perms());
    let ans = RecipeAnswer {
        recipe_toml: FIREFLIES_TOML.into(),
        contains_raw_code: false,
        contains_shader: false,
    };
    let out = session.accept_answer(
        "Purple fireflies that follow my hand and burst on the beat",
        PromptSource::Typed,
        &ans,
        false,
    );
    assert!(matches!(
        out,
        SayOutcome::PreviewReady {
            actions: [KEEP_BUTTON, TRY_AGAIN_BUTTON, CHANGE_BY_HAND_BUTTON],
            ..
        }
    ));
    assert_eq!(session.blocks().len(), 1);
    assert_eq!(session.blocks()[0].colour, "purple");
    assert!(session.keep(KeepActor::Mcp).is_err());

    let next = session.change_by_hand();
    assert_eq!(next, Ok(MakeStep::Blocks));
    let kept = session.keep(KeepActor::OwnerLaptop);
    assert!(kept.is_ok());
    assert_eq!(kept.map(|t| t.id), Ok("purple-fireflies".into()));
}

#[test]
fn invalid_raw_code_and_blockless_answers_are_refused_and_never_drawn() {
    let mut session = SaySession::new(MadeKind::RoomEffect, allowed_perms());
    let bad_toml = RecipeAnswer {
        recipe_toml: "not valid = [toml".into(),
        contains_raw_code: false,
        contains_shader: false,
    };
    assert!(matches!(
        session.accept_answer("bad", PromptSource::Typed, &bad_toml, false),
        SayOutcome::Refused(_)
    ));
    assert!(session.draft().is_none());

    let blockless = RecipeAnswer {
        recipe_toml: "form = 1\nid = \"empty-fx\"\nname = \"Empty\"\nkind = \"room_effect\"\n"
            .into(),
        contains_raw_code: false,
        contains_shader: false,
    };
    assert!(matches!(
        session.accept_answer("empty", PromptSource::Typed, &blockless, false),
        SayOutcome::Refused(msg) if msg.contains("no readable blocks")
    ));
    assert!(session.draft().is_none());

    let raw_code = RecipeAnswer {
        recipe_toml: FIREFLIES_TOML.into(),
        contains_raw_code: true,
        contains_shader: false,
    };
    assert!(matches!(
        session.accept_answer("code", PromptSource::Typed, &raw_code, false),
        SayOutcome::Refused(_)
    ));

    let shader = RecipeAnswer {
        recipe_toml: SHADER_TOML.into(),
        contains_raw_code: false,
        contains_shader: true,
    };
    assert!(matches!(
        session.accept_answer("wave", PromptSource::Typed, &shader, false),
        SayOutcome::Refused(_)
    ));

    let shader_perms = MakerPermissions {
        may_write_shaders: true,
        ..allowed_perms()
    };
    let mut shader_session = SaySession::new(MadeKind::Look, shader_perms);
    assert!(matches!(
        shader_session.accept_answer("wave", PromptSource::Typed, &shader, false),
        SayOutcome::PreviewReady { .. }
    ));
}

#[test]
fn follow_up_edits_same_draft_and_voice_and_mask_work_with_locked_eyes() {
    let mut session = SaySession::new(MadeKind::RoomEffect, allowed_perms());
    let ans = RecipeAnswer {
        recipe_toml: FIREFLIES_TOML.into(),
        contains_raw_code: false,
        contains_shader: false,
    };
    let _ = session.accept_answer(EXAMPLES[0].text, PromptSource::Voice, &ans, false);
    let follow = session.apply_follow_up("slower, more blue", PromptSource::Voice);
    assert!(follow.is_ok());
    assert_eq!(session.blocks()[0].colour, "blue");
    assert!(session.blocks()[0].speed < 1.0);
    assert_eq!(
        session.draft().map(|d| d.draft().id.as_str()),
        Some("purple-fireflies")
    );
    assert!(session.history().len() >= 4);

    let mut mask_session = SaySession::new(MadeKind::Mask, allowed_perms());
    let mask_ans = RecipeAnswer {
        recipe_toml: FOX_MASK_TOML.into(),
        contains_raw_code: false,
        contains_shader: false,
    };
    let mask_out =
        mask_session.accept_answer(EXAMPLES[1].text, PromptSource::Typed, &mask_ans, false);
    assert!(matches!(mask_out, SayOutcome::PreviewReady { .. }));
    let spec = mask_session.mask_parts();
    assert!(spec.is_some_and(|s| s.eye_patches_locked && s.subject == "fox"));
    assert!(mask_session
        .apply_follow_up("more blue", PromptSource::Typed)
        .is_ok());
    assert!(mask_session
        .mask_parts()
        .is_some_and(|s| s.parts.iter().all(|p| p.colour == "blue")));
}

#[test]
fn missing_key_offers_steps_1_and_3_and_safety_guards_stay_locked() {
    let mut session = SaySession::new(MadeKind::RoomEffect, allowed_perms());
    match session.check_before_ask(false, 2, 200) {
        AskGate::NoKey(fallback) => {
            assert_eq!(
                fallback.offered_steps,
                [MakeStep::Remix, MakeStep::Sentence]
            );
            assert!(fallback.message.contains(MakeStep::Remix.label()));
            assert!(fallback.message.contains(MakeStep::Sentence.label()));
        }
        other => panic!("expected NoKey, got {other:?}"),
    }
    assert!(matches!(
        session.check_before_ask(true, 2, 200),
        AskGate::NeedsCostAck(_)
    ));
    session.acknowledge_cost();
    assert_eq!(session.check_before_ask(true, 2, 200), AskGate::Ready);

    // White cap, flash limit, and locked eye patches stay enforced.
    let bright = vec![1.0; 100];
    let mut last = session.check_frame_safety(0.0, &bright, 2.0);
    for k in 1..10 {
        let luma = if k % 2 == 0 { 1.0 } else { 0.0 };
        last = session.check_frame_safety(f64::from(k) * 0.1, &[luma; 10], 2.0);
    }
    assert!(last.eye_patches_on);
    assert!(last.flash.softened);
    let white_check = session.check_frame_safety(2.0, &bright, 2.0);
    assert!(white_check.white_cap.softened);
    assert!(session
        .translate_error("401 invalid x-api-key")
        .message
        .contains("API key"));
}

#[test]
fn live_show_only_suggests_and_try_again_clears_preview() {
    let mut session = SaySession::new(MadeKind::RoomEffect, allowed_perms());
    let ans = RecipeAnswer {
        recipe_toml: FIREFLIES_TOML.into(),
        contains_raw_code: false,
        contains_shader: false,
    };
    let live = session.accept_answer(EXAMPLES[0].text, PromptSource::Typed, &ans, true);
    assert!(matches!(live, SayOutcome::SuggestOnly { .. }));
    assert!(session.draft().is_none());

    let preview = session.accept_answer(EXAMPLES[0].text, PromptSource::Typed, &ans, false);
    assert!(matches!(preview, SayOutcome::PreviewReady { .. }));
    session.try_again();
    assert!(session.draft().is_none());
    assert!(session.blocks().is_empty());
}
