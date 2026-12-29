//! A person's own shader file, read and checked before any graphics card sees it.
//!
//! **Nothing in lumap calls this yet, on purpose.** What a made shader draws has to pass the one
//! limiter at the output (`crate::output_safety`, using `lumap_core::made::safety`) and the
//! capability/time-bound checks (`lumap_core::made::sandbox`). Reading a
//! shader cannot tell whether it flashes: only the output limiter can hold that, and this module
//! does not. Nor can it tell how slow the shader is, or whether a loop in it ever ends.
//!
//! The file is WGSL with one function in it, and may have more of its own:
//!
//! ```wgsl
//! fn paint(at: vec2<f32>) -> vec4<f32> {
//!     return vec4<f32>(music.beat, at.x, at.y, 1.0);
//! }
//! ```
//!
//! `at` is the place in the picture, 0 to 1 across and down; the answer is red, green, blue and
//! how solid, each 0 to 1. [`check`] puts [`HEADER`], the file and lumap's own way in together.
//!
//! What a shader is handed, all in group 0. The names are the ones a made thing's file lists
//! under `[inputs]` ([`RoomInput`]); all but `surface` and `soft` must be listed there to be used.
//! [`HEADER`] is the one place the layout is written, and says what each value means.
//!
//! | Name | Binding | What it holds |
//! |---|---|---|
//! | `surface` | 0 | `size`, always there |
//! | `soft` | 1 | the sampler for the pictures, always there |
//! | `time` | 2 | `seconds`, `hour` |
//! | `music` | 3 | `loudness`, `swell`, `beat`, `beat_phase`, `bar_phase` |
//! | `mood` | 4 | `energy`, `cheer` |
//! | `surfaces` | 5 | `count` and `list`, each with an `outline` |
//! | `hands` | 6 | `count` and `list`, each with a `place` |
//! | `lamps` | 7 | `count` and `list`, each with `place`, `pulled`, `held`, `colour` |
//! | `edges` | 8 | a picture: pixels to the nearest edge |
//! | `depth` | 9 | a picture: how far things stand off the wall |
//! | `people` | 10 | a picture: above 0 where somebody is |
//!
//! **Never give [`check`] a stranger's file on the app's own thread.** The reader goes one call
//! deeper for every `+` in a long sum and for every name that leads to another, so a hostile file
//! can use up the stack, and that ends the whole program: it is not an error anyone can catch.
//! [`LONGEST`] bounds how deep, and does not make it safe. Until that is mended
//! (`todo/make-with-a-shader-file.md`) lumap may not open anybody else's shader file.

use lumap_core::made::{InputUse, RoomInput};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use wgpu::naga::front::wgsl::parse_str;
use wgpu::naga::valid::{Capabilities, ValidationFlags, Validator};
use wgpu::naga::{
    AddressSpace, Expression, Function, Handle, Module, Scalar, Span, Type, TypeInner, VectorSize,
};

/// The longest file accepted, in bytes. Chosen, not measured: several times lumap's own shaders.
pub const LONGEST: usize = 64 * 1024;

/// The vertex entry point of a checked shader: draw three corners, with no buffers.
pub const VERTEX_ENTRY: &str = "lumap_corner";

/// The fragment entry point of a checked shader.
pub const FRAGMENT_ENTRY: &str = "lumap_pixel";

/// Everything lumap hands a made shader, put in front of the person's text. Lists have room for
/// 16 lamps (`MAX_LAMPS` in lumap-vision), 8 hands (the to-do's number) and 16 surfaces (chosen).
pub const HEADER: &str = r"// What lumap gives you. Places are 0 to 1, across and down the picture.

struct Surface {
    size: vec2<f32>, // Pixels across and down.
}
struct Time {
    seconds: f32, // Since it started.
    hour: f32, // The time of day, 0 to 24.
}
struct Music {
    loudness: f32, // Right now, 0 to 1.
    swell: f32, // Over the last bar or so, 0 to 1.
    beat: f32, // 1 on a beat, then fading.
    beat_phase: f32, // 0 on a beat, rising to 1 at the next.
    bar_phase: f32, // 0 where a bar starts, rising to 1 at the next; 0 while no bars are known.
}
struct Mood {
    energy: f32, // How lively, 0 to 1.
    cheer: f32, // How cheerful, 0 to 1.
}
struct MappedSurface {
    outline: array<vec4<f32>, 4>, // Its corners in order round it; use .xy.
}
struct Surfaces {
    count: u32, // How many of the list are real.
    @align(16) list: array<MappedSurface, 16>,
}
struct Hand {
    @size(16) place: vec2<f32>,
}
struct Hands {
    count: u32,
    @align(16) list: array<Hand, 8>,
}
struct Lamp {
    place: vec2<f32>,
    pulled: f32, // 1 when its trigger is pulled, then fading.
    held: f32, // How far its trigger is held down, 0 to 1.
    colour: vec3<f32>, // Red, green and blue, each 0 to 1.
}
struct Lamps {
    count: u32,
    @align(16) list: array<Lamp, 16>,
}

@group(0) @binding(0) var<uniform> surface: Surface;
@group(0) @binding(1) var soft: sampler;
@group(0) @binding(2) var<uniform> time: Time;
@group(0) @binding(3) var<uniform> music: Music;
@group(0) @binding(4) var<uniform> mood: Mood;
@group(0) @binding(5) var<uniform> surfaces: Surfaces;
@group(0) @binding(6) var<uniform> hands: Hands;
@group(0) @binding(7) var<uniform> lamps: Lamps;
// Pictures: textureSampleLevel(edges, soft, at, 0.0).r
@group(0) @binding(8) var edges: texture_2d<f32>; // Pixels to the nearest edge.
@group(0) @binding(9) var depth: texture_2d<f32>; // Off the wall, 0 to 1.
@group(0) @binding(10) var people: texture_2d<f32>; // Above 0 where somebody is.

// Your file starts here.
";

/// lumap's own way in, put after the person's text once that has been read by itself. It starts
/// on a new line, so a comment at the end of the file cannot swallow it. A file may give a built-in
/// type's name a new meaning, so this uses only the types [`HEADER`] does.
const WAY_IN: &str = r"
struct LumapPixel {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec2<f32>,
}
@vertex
fn lumap_corner(@builtin(vertex_index) i: u32) -> LumapPixel {
    let x = f32(i & 1u) * 4.0 - 1.0;
    let y = f32(i >> 1u) * 4.0 - 1.0;
    var out: LumapPixel;
    out.clip = vec4<f32>(x, y, 0.0, 1.0);
    out.at = vec2<f32>((x + 1.0) * 0.5, 1.0 - (y + 1.0) * 0.5);
    return out;
}
@fragment
fn lumap_pixel(pixel: LumapPixel) -> @location(0) vec4<f32> {
    return paint(pixel.at);
}
";

/// Why a shader file was refused, and where in the person's own file.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("Line {line}, column {column}: {why}")]
pub struct ShaderRefusal {
    /// The line in the person's file, from 1; 1 when it is about the file as a whole.
    pub line: usize,
    /// The letter in that line, from 1.
    pub column: usize,
    /// What is wrong, in plain words.
    pub why: String,
}

/// A shader that was read, checked and found to keep to what it may do. Only [`check`] makes one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadeShader {
    wgsl: String,
    uses: BTreeSet<RoomInput>,
}

impl MadeShader {
    /// The whole shader, header and way in included: what the graphics card is given.
    pub fn wgsl(&self) -> &str {
        &self.wgsl
    }

    /// The room inputs it really reads, which may be fewer than its thing lists.
    pub const fn uses(&self) -> &BTreeSet<RoomInput> {
        &self.uses
    }
}

/// Reads and checks the shader file of a made thing that lists `inputs`, with no graphics card.
/// It says the first thing that is wrong, in the person's own line numbers.
///
/// Passing does not make it safe to show, and a hostile file can end the program here, so this is
/// not for a stranger's file on the app's own thread: see the module's words.
pub fn check(
    text: &str,
    inputs: &BTreeMap<RoomInput, InputUse>,
) -> Result<MadeShader, ShaderRefusal> {
    // Some Windows editors put this unseen mark first, and WGSL does not allow it.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if text.len() > LONGEST {
        let why = format!("The file is too long: {} KB at most.", LONGEST / 1024);
        return Err(refusal(text, 0, why));
    }
    let mut wgsl = format!("{HEADER}{text}");
    // By itself first, so what is found is the person's and not lumap's way in.
    let module = read(&wgsl, text)?;
    refuse_what_it_may_not_have(&module, text)?;
    refuse_without_paint(&module, text)?;
    let uses = inputs_used(&module, text, inputs)?;
    wgsl.push_str(WAY_IN);
    validate(&read(&wgsl, text)?, text)?;
    Ok(MadeShader { wgsl, uses })
}

fn read(wgsl: &str, text: &str) -> Result<Module, ShaderRefusal> {
    parse_str(wgsl).map_err(|error| {
        let at = error.labels().find_map(|(span, _)| in_file(span, text));
        let why = format!("lumap cannot read this: {}.", one_line(error.message()));
        refusal(text, at.unwrap_or(0), why)
    })
}

/// Refuses graphics-card things of its own, settings nobody sets, and a start of its own.
fn refuse_what_it_may_not_have(module: &Module, text: &str) -> Result<(), ShaderRefusal> {
    for (handle, var) in module.global_variables.iter() {
        let Some(at) = in_file(module.global_variables.get_span(handle), text) else {
            continue; // One of the header's.
        };
        if var.binding.is_some() || var.space != AddressSpace::Private {
            let name = var.name.as_deref().unwrap_or_default();
            let why = format!(
                "\"{name}\" asks for something lumap does not hand out. Use what lumap gives \
                 you, or write var<private> for a value of your own."
            );
            return Err(refusal(text, at, why));
        }
    }
    if let Some((handle, setting)) = module.overrides.iter().next() {
        let at = in_file(module.overrides.get_span(handle), text).unwrap_or(0);
        let name = setting.name.as_deref().unwrap_or_default();
        let why = format!("Nothing sets the override \"{name}\". Write const instead.");
        return Err(refusal(text, at, why));
    }
    if let Some(entry) = module.entry_points.first() {
        let why = format!(
            "\"{}\" is marked as a place to start, and lumap starts every shader itself. Take \
             the @ mark off and draw in fn paint(at: vec2<f32>) -> vec4<f32>.",
            entry.name
        );
        return Err(refusal(text, where_fn(text, &entry.name), why));
    }
    Ok(())
}

fn refuse_without_paint(module: &Module, text: &str) -> Result<(), ShaderRefusal> {
    let paint = module
        .functions
        .iter()
        .find(|(_, function)| function.name.as_deref() == Some("paint"));
    let Some((handle, paint)) = paint else {
        let why = "There is no fn paint(at: vec2<f32>) -> vec4<f32>. lumap calls it for every \
                   pixel.";
        return Err(refusal(text, 0, why.into()));
    };
    if takes_a_place_and_gives_a_colour(module, paint) {
        return Ok(());
    }
    let at = in_file(module.functions.get_span(handle), text).unwrap_or(0);
    let why = "paint should be written fn paint(at: vec2<f32>) -> vec4<f32>.";
    Err(refusal(text, at, why.into()))
}

fn takes_a_place_and_gives_a_colour(module: &Module, paint: &Function) -> bool {
    let is = |ty: Handle<Type>, size| {
        module.types[ty].inner
            == TypeInner::Vector {
                size,
                scalar: Scalar::F32,
            }
    };
    matches!(paint.arguments.as_slice(), [at] if is(at.ty, VectorSize::Bi))
        && matches!(&paint.result, Some(colour) if is(colour.ty, VectorSize::Quad))
}

/// The room inputs its functions read, or a refusal at the first one the thing does not list.
fn inputs_used(
    module: &Module,
    text: &str,
    listed: &BTreeMap<RoomInput, InputUse>,
) -> Result<BTreeSet<RoomInput>, ShaderRefusal> {
    let mut uses = BTreeSet::new();
    let mut unlisted: Option<(usize, RoomInput)> = None;
    for (_, function) in module.functions.iter() {
        for (handle, expression) in function.expressions.iter() {
            let Expression::GlobalVariable(global) = *expression else {
                continue;
            };
            // A name can be given only once, so one of these is always the header's.
            let name = module.global_variables[global].name.as_deref();
            let Some(input) = name.and_then(RoomInput::parse) else {
                continue;
            };
            uses.insert(input);
            if !listed.contains_key(&input) {
                let at = in_file(function.expressions.get_span(handle), text).unwrap_or(0);
                if unlisted.is_none_or(|(first, _)| at < first) {
                    unlisted = Some((at, input));
                }
            }
        }
    }
    let Some((at, input)) = unlisted else {
        return Ok(uses);
    };
    let name = input.name();
    let why = format!(
        "This uses \"{name}\", which the thing does not list. Add [inputs.{name}] to its file, \
         or take it out here."
    );
    Err(refusal(text, at, why))
}

fn validate(module: &Module, text: &str) -> Result<(), ShaderRefusal> {
    // No extras: what passes here runs on every graphics card lumap runs on.
    let mut validator = Validator::new(ValidationFlags::all(), Capabilities::empty());
    let Err(error) = validator.validate(module) else {
        return Ok(());
    };
    // The outermost place comes first (the function), the exact one last. The reasons are the
    // other way up: the exact one is the deepest source.
    let at = error
        .spans()
        .filter_map(|(span, _)| in_file(*span, text))
        .last();
    let mut why: &dyn Error = error.as_inner();
    while let Some(deeper) = why.source() {
        why = deeper;
    }
    let why = format!("This cannot be drawn: {}.", one_line(&why.to_string()));
    Err(refusal(text, at.unwrap_or(0), why))
}

/// Where `span` starts in the person's file; `None` when it is in a part lumap wrote.
fn in_file(span: Span, text: &str) -> Option<usize> {
    let at = span.to_range()?.start.checked_sub(HEADER.len())?;
    (at <= text.len()).then_some(at)
}

/// Where the function `name` is written. The reader keeps no place for an entry point.
fn where_fn(text: &str, name: &str) -> usize {
    text.match_indices(name)
        .map(|(at, _)| at)
        .find(|&at| {
            let before = &text[..at];
            let line = before.rsplit('\n').next().unwrap_or_default();
            let word = before.trim_end();
            let ends =
                !text[at + name.len()..].starts_with(|c: char| c == '_' || c.is_alphanumeric());
            word.len() < before.len() && word.ends_with("fn") && ends && !line.contains("//")
        })
        .unwrap_or(0)
}

/// A refusal at byte `at` of the person's file. Past its last word means at its last word's end.
fn refusal(text: &str, at: usize, why: String) -> ShaderRefusal {
    let before = text.get(..at.min(text.trim_end().len())).unwrap_or(text);
    let line = before.rsplit('\n').next().unwrap_or_default();
    ShaderRefusal {
        line: before.matches('\n').count() + 1,
        column: line.chars().count() + 1,
        why,
    }
}

/// The reader's words, kept to one short printable line: they may quote a stranger's file.
fn one_line(words: &str) -> String {
    words
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(200)
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "made_shader_tests.rs"]
mod tests;
