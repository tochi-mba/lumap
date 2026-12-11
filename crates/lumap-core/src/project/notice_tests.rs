use super::super::{Project, Source, SourceKind};
use super::*;
use crate::params::{ParamAddress, ParamPatch};

fn banner() -> Project {
    let mut p = Project::default();
    let s: Source = toml::from_str("id = \"top\"\nkind = \"notifications\"\n").unwrap();
    p.sources.push(s);
    p
}

fn set(p: &mut Project, name: &str, value: ParamValue) -> Result<ParamValue, ()> {
    let address = ParamAddress::parse(&format!("/source/top/{name}")).unwrap();
    p.apply_patch(&ParamPatch {
        address: address.clone(),
        value,
    })
    .map_err(|_| ())?;
    Ok(p.get_param(&address).unwrap())
}

fn look(p: &Project) -> BannerLook {
    match &p.source("top").unwrap().kind {
        SourceKind::Notifications { banner, .. } => *banner,
        _ => panic!("a banner"),
    }
}

#[test]
fn a_banner_is_rich_with_a_sweep_a_plate_and_app_colours_unless_told() {
    let mut p = banner();
    assert_eq!(look(&p), BannerLook::default());
    let saved = p.to_toml().unwrap();
    for name in ["style", "entrance", "plate", "app_colours"] {
        assert!(!saved.contains(name), "a default is not written: {name}");
    }
    assert_eq!(
        set(&mut p, "style", ParamValue::Text("Plain".into())),
        Ok(ParamValue::Text("plain".into()))
    );
    assert_eq!(
        set(&mut p, "entrance", ParamValue::Number(1.0)),
        Ok(ParamValue::Text("rise".into()))
    );
    assert_eq!(
        set(&mut p, "entrance", ParamValue::Text("none".into())),
        Ok(ParamValue::Text("none".into()))
    );
    assert_eq!(
        set(&mut p, "plate", ParamValue::Bool(false)),
        Ok(ParamValue::Bool(false))
    );
    assert_eq!(
        set(&mut p, "app_colours", ParamValue::Text("off".into())),
        Ok(ParamValue::Bool(false))
    );
    assert!(set(&mut p, "style", ParamValue::Text("loud".into())).is_err());
    assert!(set(&mut p, "entrance", ParamValue::Number(9.0)).is_err());
    assert!(set(&mut p, "plate", ParamValue::Text("maybe".into())).is_err());
    assert!(set(&mut p, "sparkle", ParamValue::Bool(true)).is_err());
    // Written beside the banner's other settings and read back the same.
    let saved = p.to_toml().unwrap();
    assert!(saved.contains("style = \"plain\""), "{saved}");
    assert!(saved.contains("entrance = \"none\""), "{saved}");
    assert!(saved.contains("plate = false"), "{saved}");
    let back = Project::from_toml(&saved).unwrap();
    assert_eq!(back.sources, p.sources);
    assert_eq!(
        look(&back),
        BannerLook {
            style: BannerStyle::Plain,
            entrance: BannerEntrance::None,
            plate: false,
            app_colours: false,
        }
    );
}

#[test]
fn a_glow_keeps_the_banners_style_live() {
    let mut p = Project::default();
    let glow: Source =
        toml::from_str("id = \"hall\"\nkind = \"notice_glow\"\nstyle = \"plain\"\n").unwrap();
    assert!(matches!(
        glow.kind,
        SourceKind::NoticeGlow {
            style: BannerStyle::Plain,
            ..
        }
    ));
    p.sources.push(glow);
    let at = ParamAddress::parse("/source/hall/style").unwrap();
    p.apply_patch(&ParamPatch {
        address: at.clone(),
        value: ParamValue::Text("rich".into()),
    })
    .unwrap();
    assert_eq!(p.get_param(&at), Some(ParamValue::Text("rich".into())));
    assert!(!p.to_toml().unwrap().contains("style"));
    assert!(p
        .apply_patch(&ParamPatch {
            address: at,
            value: ParamValue::Text("x".into()),
        })
        .is_err());
}

#[test]
fn the_choices_have_names_labels_and_indices() {
    for s in BannerStyle::ALL {
        assert_eq!(
            BannerStyle::parse(&ParamValue::Text(s.name().into())),
            Some(s)
        );
        assert!(!s.label().is_empty());
    }
    for (i, e) in BannerEntrance::ALL.into_iter().enumerate() {
        assert_eq!(
            BannerEntrance::parse(&ParamValue::Text(e.name().to_uppercase())),
            Some(e)
        );
        #[allow(clippy::cast_precision_loss)]
        let n = ParamValue::Number(i as f64);
        assert_eq!(BannerEntrance::parse(&n), Some(e));
        assert!(!e.label().is_empty());
    }
    assert_eq!(BannerStyle::parse(&ParamValue::Number(-3.0)), None);
    assert_eq!(BannerStyle::parse(&ParamValue::Number(f64::NAN)), None);
    assert_eq!(BannerLook::default().param("speed"), None);
    assert_eq!(
        BannerLook::default().apply("speed", &ParamValue::Bool(true)),
        None
    );
}
