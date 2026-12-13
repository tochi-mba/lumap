#![allow(clippy::unwrap_used)]

use super::*;

#[test]
fn pictures_encode_and_outlines_stay_inside() {
    assert!(matches!(png_reply(2, 2, vec![0; 16]), Reply::Png(_)));
    assert!(matches!(png_reply(2, 2, vec![0; 3]), Reply::Error(500, _)));
    let mut img = Rgba::new(20, 20);
    polyline(
        &mut img,
        &[
            Vec2::new(2.0, 2.0),
            Vec2::new(30.0, 2.0),
            Vec2::new(2.0, 15.0),
        ],
        true,
        [1, 2, 3, 255],
    );
    assert_eq!(img.get(5, 2), [1, 2, 3, 255]);
    ring(&mut img, Vec2::new(10.0, 10.0), 4.0, [9, 9, 9, 255]);
    assert_eq!(img.get(14, 10), [9, 9, 9, 255]);
    polyline(&mut img, &[Vec2::new(1.0, 1.0)], false, [0; 4]);
    assert!(stamp().parse::<u64>().is_ok());
    let shot = egui::ColorImage::new([2, 1], vec![egui::Color32::RED; 2]);
    assert!(matches!(color_image_png(&shot), Reply::Png(_)));
}
