//use std::io::Write;
//use std::io::stdout;

use std::ops::Deref;

pub struct SVGParser {
    src: Vec<char>,
    cursor: usize,
    mode: CoordinateMode,
    path_begin: Option<(f32, f32)>,
    last_coord: (f32, f32),
}

impl SVGParser {
    pub fn new(src: impl Deref<Target = str>) -> SVGParser {
        //let rx = Regex::new(r"(\s*m\s*(-?\d+(\.\d*)?|-?\.\d+)(\s*(,\s*|\s+))(-?\d+(\.\d*)?|-?\.\d+)|)");
        SVGParser {
            src: src.chars().collect(),
            cursor: 0,
            mode: CoordinateMode::Absolute,
            path_begin: None,
            last_coord: (0., 0.),
        }
    }

    fn next_token(&mut self) -> Option<SVGPathOp> {
        while self.cursor < self.src.len() {
            let ch = self.src[self.cursor];
            //println!("character '{}' at {}", ch, self.cursor);
            //stdout().flush();
            if ch == 'M' {
                self.cursor += 1;
                self.mode = CoordinateMode::Absolute;
                return Some(self.parse_move());
            } else if ch == 'm' {
                //println!("relative move");
                //stdout().flush();
                self.cursor += 1;
                self.mode = CoordinateMode::Relative;
                return Some(self.parse_move());
            } else if ch.is_ascii_digit() || '.' == ch || '-' == ch {
                return Some(self.parse_lineto());
            } else if 'L' == ch {
                self.cursor += 1;
                self.mode = CoordinateMode::Absolute;
                return Some(self.parse_lineto());
            } else if 'l' == ch {
                self.cursor += 1;
                self.mode = CoordinateMode::Relative;
                return Some(self.parse_lineto());
            } else if 'V' == ch {
                self.cursor += 1;
                self.mode = CoordinateMode::Absolute;
                return Some(self.parse_vertical_line());
            } else if 'v' == ch {
                self.cursor += 1;
                self.mode = CoordinateMode::Relative;
                return Some(self.parse_vertical_line());
            } else if 'H' == ch {
                self.cursor += 1;
                self.mode = CoordinateMode::Absolute;
                return Some(self.parse_horizontal_line());
            } else if 'h' == ch {
                self.cursor += 1;
                self.mode = CoordinateMode::Relative;
                return Some(self.parse_horizontal_line());
            } else if 'z' == ch || 'Z' == ch {
                self.cursor += 1;
                let xy = self.path_begin.unwrap();
                self.last_coord = xy;
                return Some(SVGPathOp::ClosePath(xy.0, xy.1));
            } else if ch.is_whitespace() {
                // cool
            } else {
                panic!(
                    " unexpected character parsing SVG path '{}' at {}",
                    ch, self.cursor
                );
            }

            self.cursor += 1;
        }

        None
    }

    fn parse_move(&mut self) -> SVGPathOp {
        let mut x = self.consume_number();
        self.consume_comma_or_space();
        let mut y = self.consume_number();
        if self.mode == CoordinateMode::Relative {
            x += self.last_coord.0;
            y += self.last_coord.1;
        }
        self.last_coord = (x, y);
        self.path_begin = Some(self.last_coord);
        SVGPathOp::Move(x, y)
    }

    fn parse_lineto(&mut self) -> SVGPathOp {
        let mut x = self.consume_number();
        self.consume_comma_or_space();
        let mut y = self.consume_number();
        if self.mode == CoordinateMode::Relative {
            x += self.last_coord.0;
            y += self.last_coord.1;
        }
        //println!("parsed line to {},{}", x,y);
        self.last_coord = (x, y);

        SVGPathOp::LineTo(x, y)
    }

    fn parse_vertical_line(&mut self) -> SVGPathOp {
        let x = self.last_coord.0;
        let mut y = self.consume_number();
        if self.mode == CoordinateMode::Relative {
            y += self.last_coord.1;
        }
        //println!("parsed vertical line to {},{}", x,y);
        self.last_coord = (x, y);

        SVGPathOp::LineTo(x, y)
    }

    fn parse_horizontal_line(&mut self) -> SVGPathOp {
        let mut x = self.consume_number();
        if self.mode == CoordinateMode::Relative {
            x += self.last_coord.0;
        }
        let y = self.last_coord.1;
        //println!("parsed vertical line to {},{}", x,y);
        self.last_coord = (x, y);

        SVGPathOp::LineTo(x, y)
    }

    #[allow(clippy::redundant_else)]
    fn consume_number(&mut self) -> f32 {
        //println!("consume_number start");
        while self.cursor < self.src.len() {
            if self.src[self.cursor].is_whitespace() {
                self.cursor += 1;
            } else {
                break;
            }
        }
        //println!("whitespace devoured");

        if self.cursor >= self.src.len() {
            panic!("failed to parse");
        }
        let begin = self.cursor;
        // does it start with a - sign?
        if '-' == self.src[self.cursor] {
            self.cursor += 1;
            if self.cursor >= self.src.len() {
                panic!("bare - where I expected a number");
            }
        }
        //println!("did I see a -?");
        // parse the stuff before the decimal point
        while self.cursor < self.src.len() {
            let ch: char = self.src[self.cursor];
            if ch.is_ascii_digit() {
                self.cursor += 1;
            } else {
                break;
            }
        }
        //println!("parsed integer portion");
        if self.cursor >= self.src.len() || self.src[self.cursor] != '.' {
            // end of string or something other than a . or digit
            if begin < self.cursor {
                let s: String = self.src[begin..self.cursor].iter().collect();
                /*let end: String;
                if self.cursor < self.src.len() {
                    end = format!("{}", self.src[self.cursor]);
                } else {
                    end = String::from("end");
                }
                println!("parsing {} from {}..{} because {}", s, begin, self.cursor, end); */
                return s.parse().unwrap();
            } else {
                panic!("no characters where I expected a number");
            }
        }

        self.cursor += 1; // advance past the decimal point

        // parse stuff after the decimal point
        while self.cursor < self.src.len() {
            let ch: char = self.src[self.cursor];
            if ch.is_ascii_digit() {
                self.cursor += 1;
            } else {
                break;
            }
        }

        let s: String = self.src[begin..self.cursor].iter().collect();
        if false {
            if self.cursor < self.src.len() {
                println!(
                    "parsing {} from {}..{} because '{}'",
                    s, begin, self.cursor, self.src[self.cursor]
                );
            } else {
                println!("parsing {} from {}..{} because end", s, begin, self.cursor);
            }
        }

        s.parse().unwrap()
    }

    fn consume_comma_or_space(&mut self) {
        //println!("consume comma or space");
        let begin = self.cursor;
        while self.cursor < self.src.len() {
            let ch = self.src[self.cursor];
            if ch == ',' {
                self.cursor += 1;
                return;
            } else if ch.is_whitespace() {
                self.cursor += 1;
            } else {
                break;
            }
        }
        if self.cursor <= begin {
            panic!("was expecting space or ,");
        }
    }
}

impl Iterator for SVGParser {
    type Item = SVGPathOp;

    fn next(&mut self) -> Option<SVGPathOp> {
        self.next_token()
    }
}

#[derive(PartialEq)]
pub enum CoordinateMode {
    Absolute,
    Relative,
}

#[derive(Debug, PartialEq)]
pub enum SVGPathOp {
    Move(f32, f32),
    LineTo(f32, f32),
    ClosePath(f32, f32),
}
