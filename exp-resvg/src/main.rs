use resvg::render::Context;
use resvg::tiny_skia::{IntRect, IntSize, Pixmap, PixmapMut};
use resvg::usvg::{Group, Node, NonZeroRect, Size, Transform, Tree, ViewBox};
use resvg::{render, usvg};
use std::error::Error;
use std::fs::File;
use std::io::Read;

fn main() -> Result<(), Box<dyn Error>> {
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
                _ => {}
            }
        }
    }

    let img_size = img_size.to_size();
    let my_transform = my_viewbox(view_rect).to_transform(img_size);
    println!(" transform {my_transform:?}");
    if true {
        let x = tree.node_by_id("layer6").expect("missing layer2");
        if true {
            let tree2 = wrap_in_tree(x, &tree, view_rect, img_size);
            let xform = my_transform;
            resvg::render(&tree2, xform, &mut pixmap_mut);
        } else {
            println!("transform {:?}", x.abs_transform());
            let ctx: Context = Context {
                max_bbox: IntRect::from_xywh(0, 200, 512, 512).unwrap(),
            };
            my_render(&mut pixmap_mut, x, &ctx);
        }
    } else {
        resvg::render(&tree, my_transform, &mut pixmap_mut);
    }

    let ofname = "/tmp/output.png";
    pixmap.save_png(ofname)?;
    println!("wrote to {ofname}");

    Ok(())
}

fn my_render(mut pixmap_mut: &mut PixmapMut, node: &Node, ctx: &Context) {
    println!("transform {:?    }", node.abs_transform());
    resvg::render::render_node(node, &ctx, node.abs_transform(), &mut pixmap_mut);
}

fn wrap_in_tree(node: &Node, orig_tree: &Tree, view_rect: NonZeroRect, img_size: Size) -> Tree {
    /* let svg = usvg::Svg {
        size: orig_tree.size(),
        view_box: orig_tree.root(),
    };*/

    let viewbox = my_viewbox(view_rect);

    let mut root: Group = Group::empty();
    root.children.push(node.clone());
    // root.transform = viewbox.to_transform(img_size);
    // root.abs_transform = root.transform;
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

fn my_viewbox(view_rect: NonZeroRect) -> ViewBox {
    usvg::tree::geom::ViewBox {
        rect: view_rect,
        aspect: Default::default(),
    }
}
