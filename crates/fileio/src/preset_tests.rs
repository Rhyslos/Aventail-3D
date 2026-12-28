//! Tests for preset files (decision 0206).

use super::*;
use paint::{Blend, Image, Mask, SmartKind, SmartMask};

fn painted(size: u32) -> Layer {
    let mut image = Image::new(size).unwrap();
    image.set_pixel(3, 4, [10, 20, 30, 255]);
    Layer::paint("Paint", image)
}

fn styled(size: u32) -> Layer {
    let mut mask = Mask::new(size, false).unwrap();
    mask.smart = Some(SmartMask::of(SmartKind::Cavities));
    let mut dirt = Layer::fill("Dirt", [50, 40, 30, 255]);
    dirt.mask = Some(mask);
    dirt.blend = Blend::Multiply;
    dirt.opacity = 0.5;
    let mut light = Layer::paint("Light", Image::new(size).unwrap());
    light.lighting = Some(paint::Lighting::default());
    Layer::group("Grime", vec![dirt, light, painted(size)])
}

#[test]
fn a_style_keeps_its_settings_but_not_its_pixels() {
    let layer = styled(256);
    let text = write_preset(&Preset::Style {
        name: "Grime".into(),
        layer: Box::new(layer.clone()),
    });
    assert!(text.contains("\"kind\": \"style\""), "readable: {text}");
    let Preset::Style { name, layer: read } = read_preset(text.as_bytes(), 256).unwrap() else {
        panic!("a style");
    };
    assert_eq!(name, "Grime");
    let children = read.children().unwrap();
    assert_eq!(children.len(), 3);
    assert_eq!(children[0].blend, Blend::Multiply);
    assert_eq!(children[0].opacity, 0.5);
    assert_eq!(
        children[0].mask.as_ref().unwrap().smart,
        Some(SmartMask::of(SmartKind::Cavities))
    );
    assert!(children[1].lighting.is_some());
    // The painted pixel isn't kept.
    assert_eq!(children[2].image().unwrap().pixel(3, 4), [0; 4]);
}

#[test]
fn a_preset_is_made_at_the_size_it_is_loaded_into() {
    let text = write_preset(&Preset::Style {
        name: "Grime".into(),
        layer: Box::new(styled(256)),
    });
    let Preset::Style { layer, .. } = read_preset(text.as_bytes(), 1024).unwrap() else {
        panic!("a style");
    };
    let set = paint::TextureSet {
        realism: false,
        glow_strength: 1.0,
        size: 1024,
        layers: vec![*layer],
        repeats: false,
    };
    assert!(set.is_valid());
}

#[test]
fn a_colour_change_is_kept_whole_and_older_apps_are_told() {
    let mut settings = paint::ColourChange {
        warmth: 0.35,
        run_on: true,
        ..Default::default()
    };
    settings.swaps.push(paint::ColourSwap {
        from: [200, 55, 50],
        to: [50, 90, 180],
    });
    let mut layer = Layer::change("Warmer", settings);
    layer.clipped = true;
    let write = |layer: Layer| {
        write_preset(&Preset::Style {
            name: "Warmer".into(),
            layer: Box::new(layer),
        })
    };
    let text = write(Layer::group("Group", vec![layer.clone()]));
    assert!(text.contains("\"format\": 2"), "{text}");
    let Preset::Style { layer: read, .. } = read_preset(text.as_bytes(), 256).unwrap() else {
        panic!("a style");
    };
    assert_eq!(read.children().unwrap()[0], layer);
    // One without is still for every app.
    assert!(write(painted(64)).contains("\"format\": 1"));
}

#[test]
fn a_material_keeps_its_colour_and_layers() {
    let preset = Preset::Material {
        name: "Wood".into(),
        colour: [0.5, 0.25, 0.1],
        layers: vec![Layer::fill("Base", [128, 64, 25, 255]), styled(512)],
    };
    let read = read_preset(write_preset(&preset).as_bytes(), 512).unwrap();
    let Preset::Material {
        name,
        colour,
        layers,
    } = read
    else {
        panic!("a material");
    };
    assert_eq!((name.as_str(), colour), ("Wood", [0.5, 0.25, 0.1]));
    assert_eq!(layers.len(), 2);
    assert_eq!(layers[0].name, "Base");
}

#[test]
fn brushes_round_trip() {
    let brush = BrushRecipe {
        name: "Chunky".into(),
        tip: 1,
        hardness: 0.7,
        spacing: 0.1,
        flow: 0.8,
        size_pressure: Some(0.2),
        flow_pressure: None,
        kind: 0,
        alignment: Some(2),
        size_curve: Some(2),
        flow_curve: None,
        form: None,
        picture: None,
    };
    let preset = Preset::Brushes {
        brushes: vec![brush.clone(), brush],
        pictures: Vec::new(),
    };
    let text = write_preset(&preset);
    // Nothing new about them: older apps read the file too.
    assert!(text.contains("\"format\": 1") && !text.contains("form\":"));
    assert_eq!(read_preset(text.as_bytes(), 256).unwrap(), preset);
}

/// A brush with everything decision 0349 brought, and its own picture.
fn formed() -> (BrushRecipe, Arc<Alpha>) {
    let own = Alpha::new(5, 3, (0..15).map(|v| v * 17).collect(), "My moss").unwrap();
    let form = paint::Form {
        roundness: 0.5,
        angle: -30.0,
        turns: paint::Turns::Pen,
        vary: paint::Vary::from_array([0.1, 0.2, 1.5, 0.4, 0.05, 0.25, 0.125]),
        grain: paint::Grain {
            coarse: 2.0,
            much: 0.75,
        },
        grow: None,
    };
    let brush = BrushRecipe {
        name: "Moss".into(),
        tip: paint::Tip::Picture.index(),
        hardness: 1.0,
        spacing: 0.6,
        flow: 1.0,
        size_pressure: None,
        flow_pressure: None,
        kind: 0,
        alignment: None,
        size_curve: None,
        flow_curve: None,
        form: Some(BrushForm::of(&form)),
        picture: Some(TipRef::of(&own)),
    };
    assert_eq!(brush.form.unwrap().form(), Some(form));
    (brush, Arc::new(own))
}

/// A decal lies on one object of one project: a saved material leaves it
/// out, in its groups too, and a style keeps the layer's other settings.
#[test]
fn presets_leave_decals_out() {
    let image = || paint::Image::new(64).unwrap();
    let mut sticker = Layer::paint("Crest", image());
    sticker.opacity = 0.5;
    sticker.decal = Some(paint::Decal {
        picture: paint::Picture::new(1, 1, vec![9, 9, 9, 255]).unwrap(),
        object: 1,
        at: glam::Vec3::ZERO,
        normal: glam::Vec3::Z,
        across: glam::Vec3::X,
        half: glam::Vec2::ONE,
        scale: glam::Vec3::ONE,
        flat: false,
    });
    let wood = Layer::fill("Wood", [90, 60, 30, 255]);
    let group = Layer::group("Signs", vec![wood.clone(), sticker.clone()]);
    let text = write_preset(&Preset::Material {
        name: "Crate".into(),
        colour: [0.5; 3],
        layers: vec![wood, sticker.clone(), group],
    });
    let Preset::Material { layers, .. } = read_preset(text.as_bytes(), 64).unwrap() else {
        panic!("a material");
    };
    assert_eq!(layers.len(), 2);
    assert_eq!(layers[1].children().unwrap().len(), 1);
    let text = write_preset(&Preset::Style {
        name: "Faint".into(),
        layer: Box::new(sticker),
    });
    let Preset::Style { layer, .. } = read_preset(text.as_bytes(), 64).unwrap() else {
        panic!("a style");
    };
    assert_eq!((layer.opacity, layer.is_made()), (0.5, false));
}

#[test]
fn a_brush_brings_its_form_and_its_picture() {
    let (brush, own) = formed();
    let leaf = BrushRecipe {
        picture: Some(TipRef::Made(sculpt::alpha::Made::Leaf.index())),
        ..brush.clone()
    };
    let preset = Preset::Brushes {
        brushes: vec![brush, leaf],
        pictures: vec![Arc::clone(&own)],
    };
    let text = write_preset(&preset);
    assert!(text.contains("\"format\": 3"));
    let read = read_preset(text.as_bytes(), 256).unwrap();
    assert_eq!(read, preset);
    let Preset::Brushes { brushes, pictures } = read else {
        panic!("brushes");
    };
    let found = brushes[0].picture.unwrap().find(&pictures).unwrap();
    assert_eq!((found.values(), found.name()), (own.values(), "My moss"));
    let leaf = brushes[1].picture.unwrap().find(&[]).unwrap();
    assert_eq!(leaf.made(), Some(sculpt::alpha::Made::Leaf));
    assert!(TipRef::Own(7).find(&pictures).is_none());
    assert!(TipRef::Made(200).find(&pictures).is_none());
}

#[test]
fn a_brush_that_grows_is_kept_and_refused_by_older_apps() {
    let (mut brush, own) = formed();
    let grow = paint::Grow {
        side: paint::Side::Right,
        lean: 35.0,
        over: 0.5,
    };
    let mut form = brush.form.unwrap().form().unwrap();
    form.grow = Some(grow);
    brush.form = Some(BrushForm::of(&form));
    let preset = Preset::Brushes {
        brushes: vec![brush],
        pictures: vec![own],
    };
    let text = write_preset(&preset);
    assert!(text.contains("\"format\": 4"));
    let read = read_preset(text.as_bytes(), 256).unwrap();
    assert_eq!(read, preset);
    let Preset::Brushes { brushes, .. } = read else {
        panic!("brushes");
    };
    let back = brushes[0].form.unwrap().form().unwrap();
    assert_eq!(back.grow, Some(grow));
    // A side no version knows, or a lean out of range: no form.
    for (was, bad) in [
        ("\"side\": 2", "\"side\": 9"),
        ("\"lean\": 35.0", "\"lean\": 350.0"),
    ] {
        let changed = text.replace(was, bad);
        assert_ne!(changed, text);
        if let Ok(Preset::Brushes { brushes, .. }) = read_preset(changed.as_bytes(), 256) {
            assert!(brushes[0].form.unwrap().form().is_none(), "{bad}");
        }
    }
}

#[test]
fn a_damaged_or_huge_picture_in_a_brush_file_is_refused() {
    let (brush, own) = formed();
    let text = write_preset(&Preset::Brushes {
        brushes: vec![brush],
        pictures: vec![own],
    });
    for (was, bad) in [
        ("\"width\": 5", "\"width\": 6"),
        ("\"width\": 5", "\"width\": 0"),
        ("\"width\": 5", "\"width\": 4000000000"),
        ("\"packed\": \"", "\"packed\": \"AAAA"),
    ] {
        let changed = text.replace(was, bad);
        assert_ne!(changed, text);
        assert!(read_preset(changed.as_bytes(), 256).is_err(), "{bad}");
    }
    // Changed bytes anywhere open or are refused, never a panic.
    let mut n = 7u32;
    let mut next = move |most: usize| {
        n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (n >> 8) as usize % most
    };
    for _ in 0..2000 {
        let mut bytes = text.clone().into_bytes();
        for _ in 0..1 + next(3) {
            let at = next(bytes.len());
            bytes[at] = 32 + next(95) as u8;
        }
        let _ = read_preset(&bytes, 64);
    }
}

#[test]
fn newer_damaged_and_wrong_files_are_refused_with_a_reason() {
    let newer = br#"{"format": 99, "kind": "brushes", "brushes": []}"#;
    assert!(read_preset(newer, 256).unwrap_err().contains("newer"));
    for bad in [
        &b""[..],
        b"not json",
        br#"{"format": 1, "kind": "teapot"}"#,
        br#"{"format": 1, "kind": "material", "name": "x", "colour": [2, 0, 0], "layers": []}"#,
        br#"{"kind": "brushes", "brushes": []}"#,
    ] {
        assert!(
            read_preset(bad, 256).is_err(),
            "{}",
            String::from_utf8_lossy(bad)
        );
    }
    // A size that isn't a texture size.
    let fine = write_preset(&Preset::Brushes {
        brushes: Vec::new(),
        pictures: Vec::new(),
    });
    assert!(read_preset(fine.as_bytes(), 8).is_err());
    // Too large.
    let huge = vec![b' '; MAX_PRESET_FILE as usize + 1];
    assert!(read_preset(&huge, 256).unwrap_err().contains("large"));
}

#[test]
fn a_layer_out_of_range_is_refused() {
    let mut layer = Layer::fill("Base", [0; 4]);
    layer.opacity = 0.5;
    let text = write_preset(&Preset::Style {
        name: "x".into(),
        layer: Box::new(layer),
    })
    .replace("0.5", "7.0");
    assert!(read_preset(text.as_bytes(), 256).is_err());
}

#[test]
fn fuzz_changed_bytes_read_or_are_refused_without_panicking() {
    let text = write_preset(&Preset::Material {
        name: "Wood".into(),
        colour: [0.5, 0.25, 0.1],
        layers: vec![styled(256)],
    });
    let bytes = text.as_bytes();
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    for _ in 0..2000 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let mut changed = bytes.to_vec();
        let at = (seed as usize) % changed.len();
        changed[at] = (seed >> 32) as u8;
        if seed.is_multiple_of(5) {
            changed.truncate(at);
        }
        let _ = read_preset(&changed, 256);
    }
}
