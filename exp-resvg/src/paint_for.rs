use std::rc::Rc;
use tiny_skia::Paint;

pub trait PaintFor<'a> {
    fn paint_for(&self, layer_id: &str) -> PaintResult2<'a>;
}

//

pub enum PaintResult2<'a> {
    Nope,
    Unchanged(Rc<Paint<'a>>),
    Target(Rc<Paint<'a>>, WrappedPaintFor<'a>, WrappedPaintFor<'a>),
}

//

pub struct PaintResult<'a> {
    pub curr_paint: Option<Rc<Paint<'a>>>,
    pub child_paint: WrappedPaintFor<'a>,
    pub after_paint: WrappedPaintFor<'a>,
}

//

pub struct WrappedPaintFor<'a>(Rc<dyn PaintFor<'a> + 'a>);

impl<'a> WrappedPaintFor<'a> {
    pub fn new(wrapped: impl PaintFor<'a> + 'a) -> Self {
        Self(Rc::new(wrapped))
    }
}

impl<'a> WrappedPaintFor<'a> {
    pub fn paint_for(self, layer_id: &str) -> PaintResult<'a> {
        match self.0.paint_for(layer_id) {
            PaintResult2::Unchanged(curr_paint) => PaintResult {
                curr_paint: Some(curr_paint),
                child_paint: self.clone(),
                after_paint: self.clone(),
            },
            PaintResult2::Target(curr_paint, child_paint, after_paint) => PaintResult {
                curr_paint: Some(curr_paint),
                child_paint,
                after_paint,
            },
            PaintResult2::Nope => PaintResult {
                curr_paint: None,
                child_paint: self.clone(),
                after_paint: self.clone(),
            },
        }
    }
}

impl Clone for WrappedPaintFor<'_> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

//

pub struct LayeringPaintFor<'a> {
    pub layer_id: String,
    pub target_paint: Rc<Paint<'a>>,
    pub obscuring_paint: Rc<Paint<'a>>,
}

impl<'a> PaintFor<'a> for LayeringPaintFor<'a> {
    fn paint_for(&self, layer_id: &str) -> PaintResult2<'a> {
        if layer_id == self.layer_id {
            let tmp1: WrappedPaintFor<'a> = StaticPaintFor::wrapped(self.target_paint.clone());
            let tmp2: WrappedPaintFor<'a> = StaticPaintFor::wrapped(self.obscuring_paint.clone());
            PaintResult2::<'a>::Target(self.target_paint.clone(), tmp1, tmp2)
        } else {
            PaintResult2::Nope
        }
    }
}

//

struct StaticPaintFor<'a> {
    paint: Rc<Paint<'a>>,
}

impl<'a> StaticPaintFor<'a> {
    fn wrapped(paint: Rc<Paint<'a>>) -> WrappedPaintFor<'a> {
        let tmp: Rc<dyn PaintFor<'a> + 'a> = Rc::new(Self { paint });
        WrappedPaintFor(tmp)
    }
}

impl<'a> PaintFor<'a> for StaticPaintFor<'a> {
    fn paint_for(&self, _layer_id: &str) -> PaintResult2<'a> {
        PaintResult2::Unchanged(self.paint.clone())
    }
}

//
//
//

#[cfg(test)]
mod test {
    use crate::paint_for::{LayeringPaintFor, PaintFor, PaintResult, WrappedPaintFor};
    use std::rc::Rc;
    use tiny_skia::{Paint, Shader};

    #[test]
    pub fn test1() {
        let mut curr: WrappedPaintFor = WrappedPaintFor::new(LayeringPaintFor {
            layer_id: "b".into(),
            target_paint: for_color(0, 0, 0xff),
            obscuring_paint: for_color(0xff, 0, 0),
        });

        {
            let x = curr.paint_for("a");

            assert!(x.curr_paint.is_none());
            curr = x.after_paint;
        }

        {
            let x = curr.paint_for("b");

            let curr_paint = x.curr_paint.unwrap();
            assert_solid_color(&curr_paint, 0.0, 0.0, 1.0);
            doot(&curr_paint, &x.child_paint);
            {
                let y = x.child_paint.paint_for("one");
                assert_solid_color(y.curr_paint.as_ref().unwrap(), 0.0, 0.0, 1.0);
            }
            curr = x.after_paint;
        }

        {
            let x = curr.paint_for("b");

            let curr_paint = x.curr_paint.unwrap();
            assert_solid_color(&curr_paint, 1.0, 0.0, 0.0);
        }
    }

    fn assert_solid_color(curr_paint: &Rc<Paint>, r: f32, g: f32, b: f32) {
        match curr_paint.shader {
            Shader::SolidColor(color) => {
                assert_eq!(color.red(), r);
                assert_eq!(color.green(), g);
                assert_eq!(color.blue(), b);
            }
            _ => panic!(),
        }
    }

    fn for_color(r: u8, g: u8, b: u8) -> Rc<Paint<'static>> {
        let mut paint = Paint::default();
        paint.set_color_rgba8(r, g, b, 0xff);
        Rc::new(paint)
    }

    pub fn doot(_paint: &Paint, _layering: &WrappedPaintFor) {}
}
