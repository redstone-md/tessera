// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The pictures of the cat, drawn for Tessera dot by dot. In each row `#`
//! is the outline, `o` the fur, `-` its stripes, `w` the white of the
//! muzzle and the paws, `p` the pink of the ears and the nose, `e` an eye
//! and `.` nothing. The cat looks to the right as it walks.

/// How many dots a picture is wide and high.
pub const WIDTH: usize = 20;
pub const HEIGHT: usize = 16;

pub type Frame = [&'static str; HEIGHT];

/// It sits and looks at who looks at it.
pub const SIT: Frame = [
    "..##......##........",
    "..#p#....#p#........",
    "..#pp####pp#........",
    "..#oo-oo-oo#........",
    ".#oooooooooo#.......",
    ".#oeeooooeeo#.......",
    ".#oeeooooeeo#.......",
    ".#oowwppwwoo#.......",
    "..#owwwwwwo#....##..",
    "...########....#oo#.",
    "..#-oowwoo-#...#o#..",
    ".#-ooowwooo-#..#o#..",
    ".#oooowwoooo#.#oo#..",
    ".#-ooowwooo-##oo#...",
    ".#oowwoowwoo#oo#....",
    "..############......",
];

/// The same with its eyes shut, for a blink.
pub const BLINK: Frame = [
    "..##......##........",
    "..#p#....#p#........",
    "..#pp####pp#........",
    "..#oo-oo-oo#........",
    ".#oooooooooo#.......",
    ".#oooooooooo#.......",
    ".#o##oooo##o#.......",
    ".#oowwppwwoo#.......",
    "..#owwwwwwo#........",
    "...########.....##..",
    "..#-oowwoo-#...#oo#.",
    ".#-ooowwooo-#..#o#..",
    ".#oooowwoooo#.#oo#..",
    ".#-ooowwooo-##oo#...",
    ".#oowwoowwoo#oo#....",
    "..############......",
];

/// Its tail to the other side.
pub const TAIL: Frame = [
    "..##......##........",
    "..#p#....#p#........",
    "..#pp####pp#........",
    "..#oo-oo-oo#........",
    ".#oooooooooo#.......",
    ".#oeeooooeeo#.......",
    ".#oeeooooeeo#.......",
    ".#oowwppwwoo#.......",
    "..#owwwwwwo#........",
    "...########.........",
    "..#-oowwoo-#........",
    ".#-ooowwooo-#...###.",
    ".#oooowwoooo#..#ooo#",
    ".#-ooowwooo-####oo#.",
    ".#oowwoowwoo#oooo#..",
    "..################..",
];

/// It was stroked, and is glad of it.
pub const GLAD: Frame = [
    "..##......##........",
    "..#p#....#p#........",
    "..#pp####pp#........",
    "..#oo-oo-oo#........",
    ".#oooooooooo#.......",
    ".#oo#oooo#oo#.......",
    ".#o#o#oo#o#o#...##..",
    ".#oowwppwwoo#..#oo#.",
    "..#owwwwwwo#...#o#..",
    "...########....#o#..",
    "..#-oowwoo-#...#o#..",
    ".#-ooowwooo-#..#o#..",
    ".#oooowwoooo#.#oo#..",
    ".#-ooowwooo-##oo#...",
    ".#oowwoowwoo#oo#....",
    "..############......",
];

/// It sleeps, curled up, and breathes.
pub const SLEEP: [Frame; 2] = [
    [
        "....................",
        "....................",
        "....................",
        "....................",
        "....................",
        "....................",
        "....................",
        ".......#######......",
        ".....##-o-o-oo##....",
        "....#oo-o-o-oooo#...",
        ".##.##o-o-o-ooooo#..",
        ".#p##p#ooooooooooo#.",
        "#oooooo#oooooooooo#.",
        "#o##o##o#oooooooo##.",
        "#owwpwwo#ooooooo#oo#",
        ".##################.",
    ],
    [
        "....................",
        "....................",
        "....................",
        "....................",
        "....................",
        "....................",
        "......########......",
        "....##-oo-oo-o##....",
        "...#oo-oo-oo-ooo#...",
        "...#oo-oo-oo-oooo#..",
        ".##.##oooooooooooo#.",
        ".#p##p#ooooooooooo#.",
        "#oooooo#oooooooooo#.",
        "#o##o##o#oooooooo##.",
        "#owwpwwo#ooooooo#oo#",
        ".##################.",
    ],
];

/// It eats from its bowl: `b` is the bowl and `f` what is in it.
pub const EAT: [Frame; 2] = [
    [
        "....................",
        "....................",
        "....................",
        "....................",
        "....................",
        ".............#...#..",
        "#...........#p#.#p#.",
        "#o#.........#po#op#.",
        "#o#.........#ooooo#.",
        ".#o##########oeooeo#",
        ".#oo-oo-oo-o#oeooeo#",
        "..#o-oo-oo-o#owpwo#.",
        "..#oooooooooo#www#..",
        "..#o#o#..#o#bbbbbbb.",
        ".#o#.#o#.#o#bbbbbbb.",
        ".#w#.#w#.#w#.bbbbb..",
    ],
    [
        "....................",
        "....................",
        "....................",
        "....................",
        ".............#...#..",
        "#...........#p#.#p#.",
        "#o#.........#po#op#.",
        "#o#.........#ooooo#.",
        "#oo#........#oeooeo#",
        ".#o##########oeooeo#",
        ".#oo-oo-oo-oo#owpwo#",
        "..#o-oo-oo-ooo#www#.",
        "..#oooooooooo#fffff.",
        "..#o#o#..#o#bbbbbbb.",
        ".#o#.#o#.#o#bbbbbbb.",
        ".#w#.#w#.#w#.bbbbb..",
    ],
];

/// It walks.
pub const WALK: [Frame; 2] = [
    [
        "....................",
        "....................",
        ".#...........#...#..",
        "#o#.........#p#.#p#.",
        "#o#.........#po#op#.",
        "#o#.........#ooooo#.",
        "#oo#........#oeooeo#",
        ".#o##########oeooeo#",
        ".#oo-oo-oo-oo#owpwo#",
        "..#o-oo-oo-ooo#www#.",
        "..#oooooooooooo##...",
        "..#oooooooooooo#....",
        "..#oo#######ooo#....",
        "..#o#o#...#o#oo#....",
        ".#o#.#o#.#o#.#o#....",
        ".#w#.#w#.#w#.#w#....",
    ],
    [
        "....................",
        "....................",
        "#............#...#..",
        "#o#.........#p#.#p#.",
        ".#o#........#po#op#.",
        ".#o#........#ooooo#.",
        "..#o#.......#oeooeo#",
        "..#o#########oeooeo#",
        "..#o-oo-oo-oo#owpwo#",
        "..#o-oo-oo-ooo#www#.",
        "..#oooooooooooo##...",
        "..#oooooooooooo#....",
        "..#ooo#####oooo#....",
        "...#o#o#.#o#o#......",
        "...#oo#...#oo#......",
        "...#ww#...#ww#......",
    ],
];

/// The heart over a cat that is glad, in dots of its own.
pub const HEART: [&str; 5] = [".##.##.", "#######", ".#####.", "..###..", "...#..."];
