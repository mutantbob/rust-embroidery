use crate::paint_for::{LayeringPaintFor, PaintResult, WrappedPaintFor};
use std::error::Error;
use std::fs::File;
use std::io::Read;
use std::rc::Rc;
use tiny_skia::{FillRule, Paint};
use tiny_skia::{IntSize, Pixmap, PixmapMut, Size};
use usvg::{Group, Node, NonZeroRect, Path, Transform, Tree};

pub mod paint_for;

fn main() -> Result<(), Box<dyn Error>> {
    mission_calibration1("/tmp/exp-svg/calibration1.png")?;
    mission_calibration2("/tmp/exp-svg/calibration2.png")?;
    mission_calibration2b("/tmp/exp-svg/calibration2b.png")?;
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
    // println!(" transform {my_transform:?}");
    let x = tree.node_by_id("omni").expect("missing omni");
    exp_paint(x, &mut pixmap_mut, my_transform);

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
    // println!(" transform {my_transform:?}");
    let x = tree.node_by_id("omni").expect("missing omni");
    exp_paint(x, &mut pixmap_mut, my_transform);

    pixmap.save_png(ofname)?;
    println!("wrote to {ofname}");

    Ok(())
}

fn mission_calibration2b(ofname: &str) -> Result<(), Box<dyn Error>> {
    let raw_svg = include_bytes!("../svg/calibration2.svg");
    let tree = usvg::Tree::from_data(raw_svg, &usvg::Options::default())?;

    let img_size =
        IntSize::from_wh(tree.size().width() as u32, tree.size().height() as u32).unwrap();
    let mut pixmap = Pixmap::new(img_size.width(), img_size.height()).unwrap();
    let mut pixmap_mut = pixmap.as_mut();

    let view_rect = extract_view_box(&tree);

    let img_size = img_size.to_size();
    let my_transform = transform_for(view_rect, img_size);
    // println!(" transform {my_transform:?}");
    let coloring = WrappedPaintFor::new(LayeringPaintFor {
        layer_id: "path9".into(),
        target_paint: Rc::new(paint_for_color(0, 0, 0xff)),
        obscuring_paint: Rc::new(paint_for_color(0xff, 0, 0)),
    });
    targeted_recursive_paint(&mut pixmap_mut, tree.root(), coloring, &my_transform, "");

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

    // println!("size: {:?}", tree.size());

    let view_rect = {
        let w = 2.0 * 105.0 / 1.09;
        // let w = 512.0;
        let h = w;
        let x = 390.0 - w * 0.5;
        let y = 574.0 - h * 0.5;
        NonZeroRect::from_xywh(x, y, w, h).unwrap()
    };

    // println!("view_rect: {view_rect:?}",);

    let img_size = IntSize::from_wh(512, 512).unwrap();

    let width = img_size.width();
    let height = img_size.height();
    let mut pixmap = Pixmap::new(width, height).unwrap();
    let mut pixmap_mut = pixmap.as_mut();

    let img_size = img_size.to_size();
    let my_transform = transform_for(view_rect, img_size);
    // println!(" transform {my_transform:?}");
    let x = tree.node_by_id("layer6").expect("missing layer2");
    exp_paint(x, &mut pixmap_mut, my_transform);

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

fn exp_paint(node: &Node, pixmap: &mut PixmapMut, outer_transform: Transform) {
    match node {
        Node::Path(path) => {
            let paint = paint_for_color(0, 0, 255);
            paint_path(pixmap, path, &paint, &outer_transform);
        }
        Node::Group(group) => {
            for child in group.children() {
                exp_paint(child, pixmap, outer_transform);
            }
        }

        Node::Image(_) => todo!("image not supported"),
        Node::Text(_) => todo!("text not supported"),
    }
}

fn paint_path(pixmap: &mut PixmapMut, path: &Path, paint: &Paint, outer_transform: &Transform) {
    let transform = path.abs_transform().post_concat(*outer_transform);
    if let Some(fill) = path.fill() {
        let fill_rule = match fill.rule() {
            usvg::FillRule::NonZero => FillRule::Winding,
            usvg::FillRule::EvenOdd => FillRule::EvenOdd,
        };
        pixmap.fill_path(path.data(), paint, fill_rule, transform, None);
    }
    if let Some(stroke) = path.stroke() {
        let stroke = stroke.to_tiny_skia();
        pixmap.stroke_path(path.data(), paint, &stroke, transform, None);
    }
}

fn targeted_recursive_paint<'a>(
    pixmap: &mut PixmapMut,
    node: &Group,
    paint_for: WrappedPaintFor<'a>,
    xform: &Transform,
    debug_prefix: &str,
) -> WrappedPaintFor<'a> {
    // println!("{debug_prefix}id={}", node.id());
    let PaintResult {
        curr_paint: _,
        child_paint: mut curr_paint,
        mut after_paint,
    } = paint_for.paint_for(node.id());
    // println!("{debug_prefix}child count {}", node.children().len());
    for child in node.children() {
        // println!("{debug_prefix}child");
        (curr_paint, after_paint) = match child {
            Node::Group(child) => {
                // println!("{debug_prefix}id={}", child.id());
                let after = targeted_recursive_paint(
                    pixmap,
                    child,
                    curr_paint,
                    xform,
                    &format!("{debug_prefix}  "),
                );
                (after.clone(), after)
            }
            Node::Path(path) => {
                let id = path.id();
                // println!("{debug_prefix}path id={id}");
                let PaintResult {
                    curr_paint,
                    after_paint,
                    ..
                } = curr_paint.paint_for(id);
                if let Some(paint) = &curr_paint {
                    paint_path(pixmap, path, paint, xform)
                }
                (after_paint.clone(), after_paint)
            }
            Node::Image(_) => todo!("image not supported"),
            Node::Text(_) => todo!("text not supported"),
        };
    }

    after_paint
}

fn paint_for_color(r: u8, g: u8, b: u8) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(r, g, b, 255);
    paint.anti_alias = false;
    paint
}
