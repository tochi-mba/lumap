use super::super::Project;
use super::super::SourceKind as K;
use crate::warp::{BezierMesh, WarpKind};

/// A show whose shapes, projector colour and playback were written as `nan` and `inf` by hand.
const NOT_PLACES: &str = r#"
schema_version = 2
name = "not places"

[[outputs]]
id = "o"
width = 1280
height = 720

[outputs.blend]
gamma = -inf

[outputs.blend.left]
width = nan

[outputs.color]
brightness = 1.0
contrast = 1.0
gamma = nan
gain = [0.9, inf, 1.1]

[[sources]]
id = "red"
kind = "solid"
color = [nan, 0.0, 0.0, 1.0]

[[sources]]
id = "clip"
kind = "video"
path = "clip.mp4"

[sources.playback]
speed = nan

[[sources]]
id = "frames"
kind = "sequence"
path = "frames"
fps = inf

[[sources]]
id = "gen"
kind = "generator"
pattern = "plasma"
speed = nan

[[surfaces]]
id = "quad"
output = "o"
source = "red"
warp = { kind = "quad", corners = [{ x = 0.1, y = 0.1 }, { x = nan, y = 0.1 }, { x = 0.9, y = 0.9 }, { x = 0.1, y = 0.9 }] }
masks = [
  { points = [{ x = 0.2, y = 0.2 }, { x = 0.8, y = nan }, { x = 0.8, y = 0.8 }], subtract = true },
  { points = [{ x = 0.2, y = 0.2 }, { x = 0.8, y = 0.2 }, { x = 0.8, y = 0.8 }], feather = inf },
]

[[surfaces]]
id = "curve"
output = "o"
source = "clip"

[surfaces.warp]
kind = "bezier"
cols = 1
rows = 1
control_points = [
  { x = 0.0, y = 0.0 }, { x = 0.33, y = 0.0 }, { x = 0.66, y = 0.0 }, { x = 1.0, y = 0.0 },
  { x = 0.0, y = 0.33 }, { x = 0.33, y = inf }, { x = 0.66, y = 0.33 }, { x = 1.0, y = 0.33 },
  { x = 0.0, y = 0.66 }, { x = 0.33, y = 0.66 }, { x = 0.66, y = 0.66 }, { x = 1.0, y = 0.66 },
  { x = 0.0, y = 1.0 }, { x = 0.33, y = 1.0 }, { x = 0.66, y = 1.0 }, { x = 1.0, y = 1.0 },
]
"#;

#[test]
fn nan_and_inf_in_shapes_colour_and_speed_open_as_defaults_and_each_is_said() {
    let p = Project::from_toml(NOT_PLACES).unwrap();
    let (_, said) = Project::from_toml_repaired(NOT_PLACES).unwrap();
    let quad = &p.surfaces[0];
    assert_eq!(quad.warp, WarpKind::default());
    assert_eq!(quad.masks.len(), 1, "{:?}", quad.masks);
    assert_eq!(quad.masks[0].feather, 0.0);
    assert_eq!(quad.masks[0].points.len(), 3);
    let flat = BezierMesh::flat(1, 1).unwrap();
    assert_eq!(p.surfaces[1].warp, WarpKind::Bezier(flat));
    let o = &p.outputs[0];
    assert_eq!(o.color.gain, [0.9, 1.0, 1.1]);
    assert_eq!(o.color.gamma, 1.0);
    assert_eq!(o.blend.left.width, 0.0);
    assert_eq!(o.blend.gamma, 2.2);
    let kinds: Vec<_> = p.sources.iter().map(|s| &s.kind).collect();
    let K::Solid { color } = kinds[0] else {
        panic!("{kinds:?}")
    };
    assert_eq!(*color, [0.0, 0.0, 0.0, 1.0]);
    let K::Video { playback, .. } = kinds[1] else {
        panic!("{kinds:?}")
    };
    assert_eq!(playback.speed, 1.0);
    let K::Sequence { fps, .. } = kinds[2] else {
        panic!("{kinds:?}")
    };
    assert_eq!(*fps, 25.0);
    let K::Generator { speed, .. } = kinds[3] else {
        panic!("{kinds:?}")
    };
    assert_eq!(*speed, 1.0);
    for needle in [
        "Surface quad's corners were not all places in the file: it covers the whole output now.",
        "Surface curve's mesh points were not all places in the file",
        "Mask 1 of surface quad had a point that was not a place in the file",
        "The soft edge of mask 2 of surface quad was inf",
        "Source clip's speed was NaN in the file, not a number: it is 1 now.",
        "The frames a second of source frames was inf in the file, not a number: it is 25 now.",
        "Output o's green gain was inf in the file, not a number: it is 1 now.",
        "Output o's gamma was NaN",
        "Output o's left blend width was NaN",
        "Output o's blend gamma was -inf in the file, not a number: it is 2.2 now.",
        "sources[gen].speed was NaN in the file, not a number: it is 1 now.",
        "sources[red].color[0] was NaN in the file, not a number: it is 0 now.",
    ] {
        assert!(
            said.iter().any(|s| s.contains(needle)),
            "{needle}: {said:?}"
        );
    }
    assert_eq!(said.len(), 12, "{said:?}");
    // What opening put right is saved as numbers and opens again with nothing to say.
    let (again, said) = Project::from_toml_repaired(&p.to_toml().unwrap()).unwrap();
    assert!(said.is_empty(), "{said:?}");
    assert_eq!(again, p);
}

#[test]
fn a_show_with_only_numbers_keeps_its_shapes_exactly() {
    let text = NOT_PLACES
        .replace("nan", "0.5")
        .replace("-inf", "2.0")
        .replace("inf", "0.5");
    let (p, said) = Project::from_toml_repaired(&text).unwrap();
    assert!(said.is_empty(), "{said:?}");
    let WarpKind::Quad(q) = &p.surfaces[0].warp else {
        panic!("{:?}", p.surfaces[0].warp)
    };
    assert_eq!(q.corners[1].x, 0.5);
    assert_eq!(p.surfaces[0].masks.len(), 2);
    assert_eq!(p.outputs[0].color.gain, [0.9, 0.5, 1.1]);
}
