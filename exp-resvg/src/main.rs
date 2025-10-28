use resvg::tiny_skia::{IntSize, Pixmap, PixmapMut, Size};
use resvg::usvg;
use resvg::usvg::{Group, Node, NonZeroRect, Transform, Tree, ViewBox};
use std::error::Error;
use std::fs::File;
use std::io::Read;
use tiny_skia::FillRule;

fn main() -> Result<(), Box<dyn Error>> {
    match 1 {
        _ => mission_dai(),
    }
}

fn mission_dai() -> Result<(), Box<dyn Error>> {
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

    if false {
        for child in tree.root().children() {
            println!("child {}", child.id());
            match child {
                Node::Group(g) => {
                    for c2 in g.children() {
                        println!("    {}", c2.id())
                    }
                }
                Node::Path(_) => {
                    println!("path");
                }
                _ => {}
            }
        }
    }

    let img_size = img_size.to_size();
    let my_transform = transform_for(view_rect, img_size);
    println!(" transform {my_transform:?}");
    let x = tree.node_by_id("layer6").expect("missing layer2");
    if true {
        exp_paint(x, &view_rect, &img_size, &mut pixmap_mut);
    } else {
        let tree2 = wrap_in_tree(x, &tree);
        let xform = my_transform;
        resvg::render(&tree2, xform, &mut pixmap_mut);
    }

    let ofname = "/tmp/output.png";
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
            let xform = ViewBox {
                rect: *view_box,
                aspect: Default::default(),
            };
            let data = path.data();
            data.segments();
            let mut paint = tiny_skia::Paint::default();
            paint.set_color_rgba8(0, 0, 255, 255);
            let fill_rule = FillRule::Winding;
            pixmap.fill_path(
                path.data(),
                &paint,
                fill_rule,
                xform.to_transform(*image_size),
                None,
            );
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

fn wrap_in_tree(node: &Node, orig_tree: &Tree) -> Tree {
    /* let svg = usvg::Svg {
        size: orig_tree.size(),
        view_box: orig_tree.root(),
    };*/

    let mut root: Group = Group::empty();
    root.children.push(node.clone());

    usvg::Tree {
        size: orig_tree.size(),
        root,
        linear_gradients: orig_tree.linear_gradients().to_vec(),
        radial_gradients: orig_tree.radial_gradients().to_vec(),
        patterns: orig_tree.patterns().to_vec(),
        clip_paths: orig_tree.clip_paths().to_vec(),
        masks: orig_tree.masks().to_vec(),
        filters: orig_tree.filters().to_vec(),
        fontdb: orig_tree.fontdb().clone(),
    }
}
