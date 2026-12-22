use super::*;
use lumap_core::made::{FieldType, MadeThing};
use std::fmt::Write;

/// The inputs of a made thing whose file lists `names`.
fn listing(names: &[&str]) -> BTreeMap<RoomInput, InputUse> {
    let mut file =
        String::from("form = 1\nid = \"glow\"\nname = \"Glow\"\nkind = \"room_effect\"\n");
    for name in names {
        writeln!(file, "[inputs.{name}]").unwrap();
    }
    MadeThing::from_toml(&file).unwrap().inputs
}

fn refused(text: &str, names: &[&str]) -> ShaderRefusal {
    match check(text, &listing(names)) {
        Err(refusal) => refusal,
        Ok(_) => panic!("expected a refusal of:\n{text}"),
    }
}

/// The line and the words `text` is refused with.
fn said(text: &str, names: &[&str]) -> (usize, String) {
    let refusal = refused(text, names);
    (refusal.line, refusal.why)
}

const GOOD: &str = "\
// Light round the lamps, on the beat.
const REACH: f32 = 0.2;
var<private> total: vec3<f32>;

fn near(at: vec2<f32>, lamp: Lamp) -> f32 {
    return max(0.0, 1.0 - distance(at, lamp.place) / REACH);
}

fn paint(at: vec2<f32>) -> vec4<f32> {
    for (var i = 0u; i < lamps.count; i++) {
        total += lamps.list[i].colour * near(at, lamps.list[i]);
    }
    let edge = textureSampleLevel(edges, soft, at, 0.0).r / surface.size.x;
    return vec4<f32>(total * music.beat + edge, 1.0);
}
";

#[test]
fn a_good_shader_passes_and_says_what_it_reads() {
    // It lists the time and does not read it, which is allowed.
    let shader = check(GOOD, &listing(&["lamps", "music", "edges", "time"])).unwrap();
    let reads: Vec<_> = shader.uses().iter().map(|input| input.name()).collect();
    assert_eq!(reads, ["edges", "lamps", "music"]);
    assert!(shader.wgsl().contains(GOOD));

    let module = parse_str(shader.wgsl()).unwrap();
    let entries: Vec<_> = module
        .entry_points
        .iter()
        .map(|e| e.name.as_str())
        .collect();
    assert_eq!(entries, [VERTEX_ENTRY, FRAGMENT_ENTRY]);
}

/// The members of a struct type, or none.
fn members(module: &Module, ty: Handle<Type>) -> Vec<(String, Handle<Type>)> {
    let TypeInner::Struct { members, .. } = &module.types[ty].inner else {
        return Vec::new();
    };
    members
        .iter()
        .map(|m| (m.name.clone().unwrap_or_default(), m.ty))
        .collect()
}

#[test]
fn the_header_hands_over_every_input_the_form_knows() {
    let module = parse_str(HEADER).unwrap();
    for input in RoomInput::ALL {
        let name = input.name();
        let mut vars = module.global_variables.iter().map(|(_, var)| var);
        let var = vars.find(|var| var.name.as_deref() == Some(name)).unwrap();
        let mut ty = var.ty;
        if input.many() {
            let all = members(&module, ty);
            assert_eq!(all[0].0, "count", "{name}");
            assert_eq!(all[1].0, "list", "{name}");
            let TypeInner::Array { base, .. } = module.types[all[1].1].inner else {
                panic!("{name} has no list");
            };
            ty = base;
        }
        for field in input.fields() {
            if field.holds == FieldType::Picture {
                assert!(
                    matches!(module.types[ty].inner, TypeInner::Image { .. }),
                    "{name}"
                );
            } else {
                assert!(
                    members(&module, ty).iter().any(|(n, _)| n == field.name),
                    "{name} has no {}",
                    field.name
                );
            }
        }
    }
}

#[test]
fn a_mistake_is_said_at_its_place_in_the_persons_own_file() {
    let text = "// Mine.\nfn paint(at: vec2<f32>) -> vec4<f32> {\n    return vec4<f32>(glow);\n}\n";
    let refusal = refused(text, &[]);
    assert_eq!((refusal.line, refusal.column), (3, 22));
    // The reader's own words may change with its version; that they name the word may not.
    assert!(refusal.why.starts_with("lumap cannot read this: "));
    assert!(refusal.why.contains("glow"), "{refusal}");
    assert_eq!(
        refusal.to_string(),
        format!("Line 3, column 22: {}", refusal.why)
    );
    // Windows line ends and the unseen mark some editors put first do not move it.
    let windows = format!("\u{feff}{}", text.replace('\n', "\r\n"));
    assert_eq!(refused(&windows, &[]), refusal);
}

#[test]
fn a_column_counts_letters_and_not_bytes() {
    let text =
        "fn paint(at: vec2<f32>) -> vec4<f32> {\n\treturn /* caf\u{e9} */ vec4<f32>(glow);\n}\n";
    let refusal = refused(text, &[]);
    assert_eq!((refusal.line, refusal.column), (2, 30));
}

#[test]
fn a_file_that_stops_too_soon_is_said_at_its_last_word() {
    let text = "fn paint(at: vec2<f32>) -> vec4<f32> {\n    return vec4<f32>(1.0);\n\n\n";
    assert_eq!(refused(text, &[]).line, 2);
}

#[test]
fn a_comment_on_the_last_line_does_not_swallow_lumaps_part() {
    let text = "fn paint(at: vec2<f32>) -> vec4<f32> { return vec4<f32>(1.0); } // done";
    assert!(check(text, &listing(&[])).is_ok());
    let (line, why) = said("\n/* never closed", &[]);
    assert_eq!(line, 2);
    assert!(why.starts_with("lumap cannot read this: "), "{why}");
}

#[test]
fn what_the_validator_finds_is_said_at_the_exact_line() {
    let text = "fn paint(at: vec2<f32>) -> vec4<f32> {\n    music.beat = 1.0;\n    \
                return vec4<f32>(1.0);\n}\n";
    let (line, why) = said(text, &["music"]);
    assert_eq!(line, 2);
    assert!(why.starts_with("This cannot be drawn: "), "{why}");
}

#[test]
fn it_may_not_ask_the_graphics_card_for_anything_of_its_own() {
    for mine in [
        "@group(1) @binding(0) var<uniform> mine: vec4<f32>;",
        "@group(0) @binding(8) var mine: texture_2d<f32>;",
        "@group(0) @binding(20) var<storage, read_write> mine: array<f32>;",
        "var<workgroup> mine: f32;",
    ] {
        let text = format!(
            "// Mine.\n{mine}\nfn paint(at: vec2<f32>) -> vec4<f32> {{ return vec4<f32>(1.0); }}\n"
        );
        assert_eq!(
            said(&text, &[]),
            (
                2,
                "\"mine\" asks for something lumap does not hand out. Use what lumap gives you, \
                 or write var<private> for a value of your own."
                    .to_string()
            ),
            "{mine}"
        );
    }
}

#[test]
fn it_may_not_start_itself() {
    let text = "// The old fn main is gone.\n\
                fn paint(at: vec2<f32>) -> vec4<f32> { return vec4<f32>(1.0); }\n\
                @fragment\n\
                fn main() -> @location(0) vec4<f32> { return vec4<f32>(1.0); }\n";
    assert_eq!(
        said(text, &[]),
        (
            4,
            "\"main\" is marked as a place to start, and lumap starts every shader itself. Take \
             the @ mark off and draw in fn paint(at: vec2<f32>) -> vec4<f32>."
                .to_string()
        )
    );
}

#[test]
fn it_may_not_read_what_its_thing_does_not_list() {
    let text = "fn paint(at: vec2<f32>) -> vec4<f32> {\n    \
                return vec4<f32>(music.beat * glow());\n}\n\
                fn glow() -> f32 {\n    return lamps.list[0].held;\n}\n";
    let music = "This uses \"music\", which the thing does not list. Add [inputs.music] to its \
                 file, or take it out here.";
    let lamps = "This uses \"lamps\", which the thing does not list. Add [inputs.lamps] to its \
                 file, or take it out here.";
    // The first in the file, though the reader meets `glow` before `paint`.
    assert_eq!(said(text, &[]), (2, music.to_string()));
    assert_eq!(said(text, &["music"]), (5, lamps.to_string()));
    assert!(check(text, &listing(&["music", "lamps"])).is_ok());
}

#[test]
fn it_needs_paint_written_the_one_way() {
    assert_eq!(
        said("\n\nfn draw() {}\n", &[]),
        (
            1,
            "There is no fn paint(at: vec2<f32>) -> vec4<f32>. lumap calls it for every pixel."
                .to_string()
        )
    );
    for wrong in [
        "fn paint(at: vec2<f32>) -> vec3<f32> { return vec3<f32>(1.0); }",
        "fn paint(at: vec3<f32>) -> vec4<f32> { return vec4<f32>(1.0); }",
        "fn paint() -> vec4<f32> { return vec4<f32>(1.0); }",
        "fn paint(at: vec2<f32>) { }",
    ] {
        assert_eq!(
            said(&format!("// Mine.\n\n{wrong}\n"), &[]),
            (
                3,
                "paint should be written fn paint(at: vec2<f32>) -> vec4<f32>.".to_string()
            ),
            "{wrong}"
        );
    }
}

#[test]
fn it_may_not_leave_a_setting_for_nobody_to_set() {
    let text = "override speed: f32;\n\
                fn paint(at: vec2<f32>) -> vec4<f32> { return vec4<f32>(speed); }\n";
    assert_eq!(
        said(text, &[]),
        (
            1,
            "Nothing sets the override \"speed\". Write const instead.".to_string()
        )
    );
}

#[test]
fn it_may_not_take_a_name_lumap_uses() {
    let paint = "fn paint(at: vec2<f32>) -> vec4<f32> { return vec4<f32>(1.0); }";
    for name in ["time", "lumap_pixel"] {
        let (line, why) = said(&format!("{paint}\nconst {name} = 1.0;\n"), &[]);
        assert_eq!(line, 2, "{why}");
        assert!(why.starts_with("lumap cannot read this: "), "{why}");
        assert!(why.contains(name), "{why}");
    }
}

#[test]
fn a_built_in_name_it_reuses_does_not_reach_lumaps_part() {
    let text = "fn i32(n: u32) -> vec2<f32> { return vec2<f32>(0.0); }\n\
                fn paint(at: vec2<f32>) -> vec4<f32> { return vec4<f32>(i32(1u), at); }\n";
    assert!(check(text, &listing(&[])).is_ok());
}

#[test]
fn a_file_too_long_is_refused_unread() {
    let text = "/".repeat(LONGEST + 1);
    assert_eq!(
        said(&text, &[]),
        (1, "The file is too long: 64 KB at most.".to_string())
    );
}

/// Reading cannot judge light. This one flashes 15 times a second and passes, which is why
/// nothing may draw a checked shader except through the limiter at the output.
#[test]
fn a_shader_that_flashes_passes_here() {
    let text = "fn paint(at: vec2<f32>) -> vec4<f32> {\n    \
                return vec4<f32>(step(0.5, fract(time.seconds * 15.0)));\n}\n";
    assert!(check(text, &listing(&["time"])).is_ok());
}
