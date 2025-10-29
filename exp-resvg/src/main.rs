use std::error::Error;
use std::fs::File;
use std::io::Read;
use tiny_skia::{FillRule, Stroke};
use tiny_skia::{IntSize, Pixmap, PixmapMut, Size};
use usvg::{Node, NonZeroRect, Transform, Tree};

fn main() -> Result<(), Box<dyn Error>> {
    mission_calibration1("/tmp/exp-svg/calibration1.png")?;
    mission_calibration2("/tmp/exp-svg/calibration2.png")?;
    mission_dai("/tmp/exp-svg/dai.png")?;
    Ok(())
}

fn mission_calibration1(ofname: &str) -> Result<(), Box<dyn Error>> {
    let raw_svg = include_bytes!("../svg/calibration1.svg");
    let tree = usvg::Tree::from_data(raw_svg, &usvg::Options::default())?;

    let img_size = IntSize::from_wh(400, 400).unwrap();
    let mut pixmap = Pixmap::new(img_size.width(), img_size.height()).unwrap();
    let mut pixmap_mut = pixmap.as_mut();

    let view_rect = extract_view_box(&tree);

    let img_size = img_size.to_size();
    let my_transform = transform_for(view_rect, img_size);
    println!(" transform {my_transform:?}");
    let x = tree.node_by_id("omni").expect("missing omni");
    exp_paint(x, &view_rect, &img_size, &mut pixmap_mut);

    pixmap.save_png(ofname)?;
    println!("wrote to {ofname}");

    Ok(())
}

fn mission_calibration2(ofname: &str) -> Result<(), Box<dyn Error>> {
    let raw_svg = include_bytes!("../svg/calibration2.svg");
    let tree = usvg::Tree::from_data(raw_svg, &usvg::Options::default())?;

    let img_size =
        IntSize::from_wh(tree.size().width() as u32, tree.size().height() as u32).unwrap();
    let mut pixmap = Pixmap::new(img_size.width(), img_size.height()).unwrap();
    let mut pixmap_mut = pixmap.as_mut();

    let view_rect = extract_view_box(&tree);

    let img_size = img_size.to_size();
    let my_transform = transform_for(view_rect, img_size);
    println!(" transform {my_transform:?}");
    let x = tree.node_by_id("omni").expect("missing omni");
    exp_paint(x, &view_rect, &img_size, &mut pixmap_mut);

    pixmap.save_png(ofname)?;
    println!("wrote to {ofname}");

    Ok(())
}

fn extract_view_box(tree: &Tree) -> NonZeroRect {
    let sz = tree.size();
    NonZeroRect::from_xywh(0.0, 0.0, sz.width(), sz.height()).unwrap()
}

fn mission_dai(ofname: &str) -> Result<(), Box<dyn Error>> {
    let mut f = File::open("/home/thoth/art/2019/dai-kenja/dai-kenja.svg")?;
    let mut raw_svg = vec![];
    f.read_to_end(&mut raw_svg)?;
    let tree = usvg::Tree::from_data(&raw_svg, &usvg::Options::default())?;

    let sz = tree.size();
    println!("size: {:?}", sz);

    let view_rect = {
        let w = 2.0 * 105.0 / 1.09;
        // let w = 512.0;
        let h = w;
        let x = 390.0 - w * 0.5;
        let y = 574.0 - h * 0.5;
        NonZeroRect::from_xywh(x, y, w, h).unwrap()
    };

    println!("view_rect: {view_rect:?}",);

    let img_size = IntSize::from_wh(512, 512).unwrap();

    let width = img_size.width();
    let height = img_size.height();
    let mut pixmap = Pixmap::new(width, height).unwrap();
    let mut pixmap_mut = pixmap.as_mut();

    let img_size = img_size.to_size();
    let my_transform = transform_for(view_rect, img_size);
    println!(" transform {my_transform:?}");
    let x = tree.node_by_id("layer6").expect("missing layer2");
    exp_paint(x, &view_rect, &img_size, &mut pixmap_mut);

    pixmap.save_png(ofname)?;
    println!("wrote to {ofname}");

    Ok(())
}

fn transform_for(vr: NonZeroRect, img_size: Size) -> Transform {
    let sx = img_size.width() / vr.width();
    let sy = img_size.height() / vr.height();

    let (sx, sy) = {
        let s = if sx > sy { sy } else { sx };

        (s, s)
    };

    let x = -vr.x() * sx;
    let y = -vr.y() * sy;
    let w = img_size.width() - vr.width() * sx;
    let h = img_size.height() - vr.height() * sy;

    let (tx, ty) = my_aligned_pos(x, y, w, h);
    Transform::from_row(sx, 0.0, 0.0, sy, tx, ty)
}

fn my_aligned_pos(x: f32, y: f32, w: f32, h: f32) -> (f32, f32) {
    (x + w / 2.0, y + h / 2.0)
}

fn exp_paint(node: &Node, view_box: &NonZeroRect, image_size: &Size, pixmap: &mut PixmapMut) {
    match node {
        Node::Path(path) => {
            let data = path.data();
            data.segments();
            let mut paint = tiny_skia::Paint::default();
            paint.set_color_rgba8(0, 0, 255, 255);
            paint.anti_alias = false;
            let fill_rule = FillRule::Winding;
            let transform = if false {
                transform_for(*view_box, *image_size)
            } else {
                path.abs_transform()
                    .post_concat(transform_for(*view_box, *image_size))
            };
            if path.fill().is_some() {
                pixmap.fill_path(path.data(), &paint, fill_rule, transform, None);
            }
            if let Some(stroke) = path.stroke() {
                let stroke = stroke.to_tiny_skia();
                pixmap.stroke_path(path.data(), &paint, &stroke, transform, None);
            }
        }
        Node::Group(group) => {
            for child in group.children() {
                exp_paint(child, view_box, image_size, pixmap);
            }
        }

        Node::Image(_) => todo!("image not supported"),
        Node::Text(_) => todo!("text not supported"),
    }
}
