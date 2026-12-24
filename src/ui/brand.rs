//! Keep the mark on the pixel grid at any scale. Transparent cells show the page wash.
use super::{R, Ui};

const FLOWER: [&[u8; 31]; 31] = [
    b"......######.......######......",
    b"....##lllhhh##...##hhhlll##....",
    b"...#lwwlllhhh##.##hhhlllwwl#...",
    b"..#lwwllhhhhvv###vvhhhhllwwl#..",
    b"..#lwlhlhhvvvvp#pvvvvhhlhlwl#..",
    b"..#lllhhhvvvvpp#ppvvvvhhhlll#..",
    b"..#lhhhvvhvvppp#pppvvhvvhhhl#..",
    b"...#hhvvvvlvp#####pvlvvvvhh#...",
    b"...#vvvvvvv##yy#yy##vvvvvvv#...",
    b"..####ppvv#ww##y##yy#vvpp####..",
    b".#llhh##p#www#yyy#yyy#p##hhll#.",
    b"#lwwllhh##yy#yyyyy#yy##hhllwwl#",
    b"#lwllhhh#yyy#yyyyy#yyg#hhhllwl#",
    b"#llhhvvv#yyy#yyyyy#ygg#vvvhhll#",
    b"#lhhvvvv###############vvvvhhl#",
    b"#hhvvvvv#yyg#yyyyg#ggg#vvvvvhh#",
    b"#hvvvvvp#ygg#yyygg#ggg#pvvvvvh#",
    b".#vvvpppp#gg#yyggg#gg#ppppvvv#.",
    b".#vppppdd#ggg#ggg#ggg#ddppppv#.",
    b"..#ppdddpp#gg##g##gg#ppdddpp#..",
    b"...#####plv##gg#gg##vlp#####...",
    b"......#pllvpp#####ppvllp#......",
    b"......#lhvvpvvvhvvvpvvhl#......",
    b"......#lhvvvhhhvhhhvvvhl#......",
    b"......#lhvvvvvvvvvvvvvhl#......",
    b"......#hvvvvvvvpvvvvvvvh#......",
    b".......#vvvvvvpppvvvvvv#.......",
    b".......#pvvvvpppppvvvvp#.......",
    b"........#ppppppppppppp#........",
    b".........##ppppppppp##.........",
    b"...........#########...........",
];

impl Ui<'_> {
    pub(super) fn brand(&mut self, x: i32, y: i32, size: i32, t: f32) {
        let side = (size as f32 * (0.92 + 0.08 * t)).round() as i32;
        let edge = |i: i32| (i * side + 15) / 31 - side / 2;
        for (i, row) in FLOWER.iter().enumerate() {
            let top = y + edge(i as i32);
            let bottom = y + edge(i as i32 + 1);
            let mut left = x + edge(0);
            let mut col = 0;
            while col < row.len() {
                let pixel = row[col];
                col += 1;
                while row.get(col) == Some(&pixel) {
                    col += 1;
                }
                let right = x + edge(col as i32);
                let color = match pixel {
                    b'#' => 0xff2e1554,
                    b'd' => 0xff482094,
                    b'p' => 0xff622ad1,
                    b'v' => 0xff8243f3,
                    b'h' => 0xffa670ff,
                    b'l' => 0xffca9dff,
                    b'w' => 0xfffff6db,
                    b'y' => 0xffffe477,
                    b'g' => 0xffffb338,
                    _ => 0,
                };
                if color != 0 {
                    self.c.fill(R(left, top, right, bottom), color);
                }
                left = right;
            }
        }
    }
}
