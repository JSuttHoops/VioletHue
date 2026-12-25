//! Consistent 24 unit strokes. UI symbols never depend on emoji availability.
use engine::violet::{Canvas, Color, Rect};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Icon {
    Back,
    Forward,
    Down,
    Up,
    Search,
    Plus,
    Tabs,
    Dots,
    Close,
    Stop,
    Reload,
    Star,
    Starred,
    Gear,
    Pinbox,
    List,
    Check,
    Link,
    Book,
    Find,
    Home,
    Shift,
    Erase,
    Arrow,
    ZoomIn,
    Eye,
    Globe,
    Shield,
    Info,
    Pause,
    Trash,
}
pub fn draw(c: &mut Canvas, icon: Icon, x: i32, y: i32, size: i32, ink: Color) {
    let s = size as f32 / 24.;
    let f = |a: f32| x as f32 + (a - 12.) * s;
    let g = |a: f32| y as f32 + (a - 12.) * s;
    let t = 1.68 * s;
    let line = |c: &mut Canvas, pts: &[(f32, f32)]| {
        for p in pts.windows(2) {
            c.line(f(p[0].0), g(p[0].1), f(p[1].0), g(p[1].1), t, ink);
        }
    };
    let circ = |c: &mut Canvas, a: f32, b: f32, r: f32| c.ring(f(a), g(b), r * s, t, ink);
    let dot = |c: &mut Canvas, a: f32, b: f32, r: f32| c.circle(f(a), g(b), r * s, ink);
    let rounded = |c: &mut Canvas, x1: f32, y1: f32, x2: f32, y2: f32, r: f32| {
        let a = f(x1);
        let b = g(y1);
        let d = f(x2);
        let e = g(y2);
        let r = r * s;
        for (xx, yy, start, end) in [
            (a + r, b + r, PI / 2., PI),
            (d - r, b + r, 0., PI / 2.),
            (a + r, e - r, -PI, -PI / 2.),
            (d - r, e - r, -PI / 2., 0.),
        ] {
            c.arc(xx, yy, r, t, start, end, ink);
        }
        for yy in [b, e] {
            c.line(a + r, yy, d - r, yy, t, ink);
        }
        for xx in [a, d] {
            c.line(xx, b + r, xx, e - r, t, ink);
        }
    };
    use Icon::*;
    match icon {
        Back => line(c, &[(15.5, 4.), (7.5, 12.), (15.5, 20.)]),
        Forward => line(c, &[(8.5, 4.), (16.5, 12.), (8.5, 20.)]),
        Down => line(c, &[(5., 8.5), (12., 15.5), (19., 8.5)]),
        Up => line(c, &[(5., 15.5), (12., 8.5), (19., 15.5)]),
        Arrow => {
            line(c, &[(3., 12.), (20., 12.)]);
            line(c, &[(13., 5.), (20., 12.), (13., 19.)]);
        }
        Plus => {
            line(c, &[(3., 12.), (21., 12.)]);
            line(c, &[(12., 3.), (12., 21.)]);
        }
        Close => {
            line(c, &[(5., 5.), (19., 19.)]);
            line(c, &[(5., 19.), (19., 5.)]);
        }
        Dots => {
            for a in [5., 12., 19.] {
                dot(c, a, 12., 1.65);
            }
        }
        Tabs => {
            rounded(c, 7., 3., 21., 17., 3.);
            line(c, &[(3., 8.), (3., 18.), (4., 20.), (6., 21.), (16., 21.)]);
        }
        Search | ZoomIn => {
            circ(c, 10., 10., 7.5);
            line(c, &[(15.5, 15.5), (21.5, 21.5)]);
            if icon != Search {
                line(c, &[(6.5, 10.), (13.5, 10.)]);
            }
            if icon == ZoomIn {
                line(c, &[(10., 6.5), (10., 13.5)]);
            }
        }
        Stop => c.round_rect(
            Rect::new(f(5.) as i32, g(5.) as i32, f(19.) as i32, g(19.) as i32),
            2.4 * s,
            ink,
        ),
        Pause => {
            line(c, &[(8., 5.), (8., 19.)]);
            line(c, &[(16., 5.), (16., 19.)]);
        }
        Reload => {
            c.arc(f(12.), g(12.5), 8.3 * s, t, -PI, 0.08, ink);
            c.arc(f(12.), g(12.5), 8.3 * s, t, 0.74, PI, ink);
            line(c, &[(18., 2.), (18., 7.), (13., 7.)]);
        }
        Check => line(c, &[(3., 12.), (9., 18.), (21., 5.)]),
        Star | Starred => {
            let mut pts = vec![];
            for n in 0..=10 {
                let a = n as f32 * PI / 5. - PI / 2.;
                let r = if n % 2 == 0 { 10. } else { 5.3 };
                pts.push((12. + a.cos() * r, 12.5 + a.sin() * r));
            }
            if icon == Starred {
                for p in pts.windows(2) {
                    c.triangle(
                        [
                            [f(12.), g(12.)],
                            [f(p[0].0), g(p[0].1)],
                            [f(p[1].0), g(p[1].1)],
                        ],
                        ink,
                    );
                }
            }
            line(c, &pts);
        }
        Gear => {
            circ(c, 12., 12., 7.8);
            circ(c, 12., 12., 3.1);
            for i in 0..8 {
                let a = TAU * i as f32 / 8.;
                line(
                    c,
                    &[
                        (12. + 7.8 * a.cos(), 12. + 7.8 * a.sin()),
                        (12. + 10. * a.cos(), 12. + 10. * a.sin()),
                    ],
                );
            }
        }
        Pinbox => {
            rounded(c, 2., 4., 22., 9., 1.5);
            line(
                c,
                &[
                    (4., 9.),
                    (4., 19.),
                    (5., 20.),
                    (19., 20.),
                    (20., 19.),
                    (20., 9.),
                ],
            );
            line(c, &[(10., 13.), (14., 13.)]);
        }
        List => {
            for y in [5., 12., 19.] {
                dot(c, 3., y, 1.15);
                line(c, &[(8., y), (21., y)]);
            }
        }
        Link => {
            line(c, &[(9., 15.), (15., 9.)]);
            let pts = [
                (10., 8.),
                (14., 4.),
                (16.5, 3.),
                (19., 3.7),
                (20.8, 5.6),
                (21., 8.),
                (20., 10.),
                (16., 14.),
            ];
            line(c, &pts);
            line(c, &pts.map(|(x, y)| (24. - x, 24. - y)));
        }
        Book => {
            rounded(c, 4., 2., 18., 19., 2.);
            line(c, &[(8., 22.), (19., 22.), (21., 20.), (21., 6.)]);
            for y in [6., 10., 14.] {
                line(c, &[(7.5, y), (if y == 14. { 12. } else { 14.5 }, y)]);
            }
        }
        Find => {
            line(
                c,
                &[
                    (9., 20.),
                    (5., 20.),
                    (4., 19.),
                    (4., 4.),
                    (5., 3.),
                    (16., 3.),
                    (17., 4.),
                    (17., 9.),
                ],
            );
            line(c, &[(7.5, 7.), (13.5, 7.)]);
            line(c, &[(7.5, 11.), (10., 11.)]);
            circ(c, 15., 16., 4.);
            line(c, &[(18., 19.), (21., 22.)]);
        }
        Home => line(
            c,
            &[
                (3., 10.),
                (12., 3.),
                (21., 10.),
                (21., 20.),
                (15., 20.),
                (15., 14.),
                (9., 14.),
                (9., 20.),
                (3., 20.),
                (3., 10.),
            ],
        ),
        Shift => line(
            c,
            &[
                (2., 13.),
                (12., 3.),
                (22., 13.),
                (17., 13.),
                (17., 20.),
                (7., 20.),
                (7., 13.),
                (2., 13.),
            ],
        ),
        Erase => {
            line(
                c,
                &[
                    (1.5, 12.),
                    (8., 4.5),
                    (20., 4.5),
                    (22., 6.5),
                    (22., 17.5),
                    (20., 19.5),
                    (8., 19.5),
                    (1.5, 12.),
                ],
            );
            line(c, &[(11., 9.), (17., 15.)]);
            line(c, &[(17., 9.), (11., 15.)]);
        }
        Eye => {
            line(
                c,
                &[
                    (1.5, 12.),
                    (6., 7.),
                    (12., 5.),
                    (18., 7.),
                    (22.5, 12.),
                    (18., 17.),
                    (12., 19.),
                    (6., 17.),
                    (1.5, 12.),
                ],
            );
            circ(c, 12., 12., 3.);
        }
        Globe => {
            circ(c, 12., 12., 9.);
            line(c, &[(3., 12.), (21., 12.)]);
            for i in [-1., 1.] {
                line(
                    c,
                    &[
                        (12., 3.),
                        (12. + i * 3., 7.),
                        (12. + i * 4., 12.),
                        (12. + i * 3., 17.),
                        (12., 21.),
                    ],
                );
            }
        }
        Shield => {
            line(
                c,
                &[
                    (12., 2.),
                    (21., 5.5),
                    (20., 14.),
                    (17., 18.5),
                    (12., 22.),
                    (7., 18.5),
                    (4., 14.),
                    (3., 5.5),
                    (12., 2.),
                ],
            );
            line(c, &[(8., 11.5), (11., 14.5), (16., 9.)]);
        }
        Info => {
            circ(c, 12., 12., 9.);
            dot(c, 12., 8., 1.1);
            line(c, &[(12., 11.5), (12., 16.)]);
        }
        Trash => {
            line(c, &[(3., 6.), (21., 6.)]);
            line(c, &[(9., 3.), (15., 3.)]);
            line(c, &[(5., 7.), (6., 21.), (18., 21.), (19., 7.)]);
            line(c, &[(10., 10.), (10., 17.)]);
            line(c, &[(14., 10.), (14., 17.)]);
        }
    }
}
