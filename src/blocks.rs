//! The rules of the block puzzle, kept apart from the drawing so they can be
//! tested. The board is a square grid; each block is a small shape of cells.
//! A block is placed where it fits; any row or column that is then full is
//! cleared. Ported from the web game's `blocks.js`.

use crate::rng::Rng;

pub const SIZE: usize = 8;

/// A cell is empty or holds a colour.
pub type Cell = Option<[u8; 3]>;
pub type Board = [[Cell; SIZE]; SIZE];

pub struct Shape {
    pub cells: &'static [(usize, usize)],
    pub colour: [u8; 3],
}

impl Shape {
    pub fn rows(&self) -> usize {
        1 + self.cells.iter().map(|c| c.0).max().unwrap_or(0)
    }
    pub fn cols(&self) -> usize {
        1 + self.cells.iter().map(|c| c.1).max().unwrap_or(0)
    }
}

const fn rgb(v: u32) -> [u8; 3] {
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

pub const SHAPES: [Shape; 19] = [
    Shape { cells: &[(0, 0)], colour: rgb(0xFFBE0B) },
    Shape { cells: &[(0, 0), (0, 1)], colour: rgb(0x3A86FF) },
    Shape { cells: &[(0, 0), (1, 0)], colour: rgb(0x3A86FF) },
    Shape { cells: &[(0, 0), (0, 1), (0, 2)], colour: rgb(0x2A9D8F) },
    Shape { cells: &[(0, 0), (1, 0), (2, 0)], colour: rgb(0x2A9D8F) },
    Shape { cells: &[(0, 0), (0, 1), (0, 2), (0, 3)], colour: rgb(0xE63946) },
    Shape { cells: &[(0, 0), (1, 0), (2, 0), (3, 0)], colour: rgb(0xE63946) },
    Shape { cells: &[(0, 0), (0, 1), (1, 0), (1, 1)], colour: rgb(0xFF70A6) },
    Shape { cells: &[(0, 0), (1, 0), (1, 1)], colour: rgb(0x8338EC) },
    Shape { cells: &[(0, 1), (1, 0), (1, 1)], colour: rgb(0x8338EC) },
    Shape { cells: &[(0, 0), (0, 1), (1, 0)], colour: rgb(0x8338EC) },
    Shape { cells: &[(0, 0), (0, 1), (1, 1)], colour: rgb(0x8338EC) },
    Shape { cells: &[(0, 0), (1, 0), (2, 0), (2, 1)], colour: rgb(0xF4A261) },
    Shape { cells: &[(0, 0), (0, 1), (0, 2), (1, 0)], colour: rgb(0xF4A261) },
    Shape { cells: &[(0, 0), (0, 1), (0, 2), (1, 1)], colour: rgb(0x06D6A0) },
    Shape { cells: &[(0, 1), (1, 0), (1, 1), (2, 1)], colour: rgb(0x06D6A0) },
    Shape { cells: &[(0, 0), (0, 1), (1, 1), (1, 2)], colour: rgb(0xEF476F) },
    Shape { cells: &[(0, 1), (0, 2), (1, 0), (1, 1)], colour: rgb(0xEF476F) },
    Shape {
        cells: &[(0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (1, 2), (2, 0), (2, 1), (2, 2)],
        colour: rgb(0x118AB2),
    },
];

pub fn empty_board() -> Board {
    [[None; SIZE]; SIZE]
}

pub fn fits(board: &Board, shape: &Shape, row: usize, col: usize) -> bool {
    shape.cells.iter().all(|&(r, c)| {
        let (y, x) = (row + r, col + c);
        y < SIZE && x < SIZE && board[y][x].is_none()
    })
}

/// Rows and columns that would be full with the shape placed at row, col.
fn lines_after(board: &Board, shape: &Shape, row: usize, col: usize) -> (Vec<usize>, Vec<usize>) {
    let taken = |y: usize, x: usize| board[y][x].is_some() || shape.cells.iter().any(|&(r, c)| row + r == y && col + c == x);
    let rows = (0..SIZE).filter(|&i| (0..SIZE).all(|j| taken(i, j))).collect();
    let cols = (0..SIZE).filter(|&i| (0..SIZE).all(|j| taken(j, i))).collect();
    (rows, cols)
}

/// Where a block went and which lines it cleared.
#[derive(Debug, PartialEq, Eq)]
pub struct Placed {
    pub cells: Vec<(usize, usize)>,
    pub rows: Vec<usize>,
    pub cols: Vec<usize>,
}

/// Places the shape and clears full lines. `None` if it does not fit.
pub fn place(board: &mut Board, shape: &Shape, row: usize, col: usize) -> Option<Placed> {
    if !fits(board, shape, row, col) {
        return None;
    }
    let cells: Vec<(usize, usize)> = shape.cells.iter().map(|&(r, c)| (row + r, col + c)).collect();
    let (rows, cols) = lines_after(board, shape, row, col);
    for &(y, x) in &cells {
        board[y][x] = Some(shape.colour);
    }
    for &y in &rows {
        board[y] = [None; SIZE];
    }
    for &x in &cols {
        for line in board.iter_mut() {
            line[x] = None;
        }
    }
    Some(Placed { cells, rows, cols })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    pub row: usize,
    pub col: usize,
    pub lines: usize,
}

/// Where the block goes when a child answers it. Prefers the spot that
/// clears the most lines, then the one that touches the most filled cells
/// and walls (keeping the board tidy so more blocks fit later), then the top
/// left. `None` if it fits nowhere.
pub fn best_placement(board: &Board, shape: &Shape) -> Option<Spot> {
    let mut best: Option<(Spot, usize)> = None;
    for row in 0..=SIZE - shape.rows() {
        for col in 0..=SIZE - shape.cols() {
            if !fits(board, shape, row, col) {
                continue;
            }
            let (rows, cols) = lines_after(board, shape, row, col);
            let lines = rows.len() + cols.len();
            let mut touch = 0;
            for &(r, c) in shape.cells {
                for (dy, dx) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                    let y = (row + r) as i32 + dy;
                    let x = (col + c) as i32 + dx;
                    if y < 0 || y >= SIZE as i32 || x < 0 || x >= SIZE as i32 || board[y as usize][x as usize].is_some() {
                        touch += 1;
                    }
                }
            }
            let value = lines * 100 + touch;
            if best.is_none_or(|(_, v)| value > v) {
                best = Some((Spot { row, col, lines }, value));
            }
        }
    }
    best.map(|(spot, _)| spot)
}

pub fn fits_somewhere(board: &Board, shape: &Shape) -> bool {
    best_placement(board, shape).is_some()
}

/// Picks shapes (indexes into `SHAPES`) for a new tray. Big shapes are less
/// likely, and at least one of them always fits the board if any shape could.
pub fn pick_shapes(board: &Board, n: usize, rand: &mut Rng) -> Vec<usize> {
    let weight = |s: &Shape| if s.cells.len() >= 9 { 0.4 } else if s.cells.len() >= 4 { 0.8 } else { 1.0 };
    let total: f64 = SHAPES.iter().map(weight).sum();
    let one = |rand: &mut Rng| {
        let mut r = rand.next_f64() * total;
        for (i, s) in SHAPES.iter().enumerate() {
            r -= weight(s);
            if r <= 0.0 {
                return i;
            }
        }
        SHAPES.len() - 1
    };
    let mut out: Vec<usize> = (0..n).map(|_| one(rand)).collect();
    if !out.iter().any(|&i| fits_somewhere(board, &SHAPES[i])) {
        let fitting: Vec<usize> = (0..SHAPES.len()).filter(|&i| fits_somewhere(board, &SHAPES[i])).collect();
        if !fitting.is_empty() && !out.is_empty() {
            out[0] = *rand.pick(&fitting);
        }
    }
    out
}

/// Points for placing a block: one per cell, plus a growing bonus per line.
pub fn points(cells: usize, lines: usize) -> u32 {
    (cells + 10 * lines * lines) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(n: usize) -> &'static Shape {
        SHAPES.iter().find(|s| s.cells.len() == n && s.rows() == 1).unwrap()
    }
    fn dot() -> &'static Shape {
        &SHAPES[0]
    }
    fn square3() -> &'static Shape {
        SHAPES.iter().find(|s| s.cells.len() == 9).unwrap()
    }
    const RED: Cell = Some([255, 0, 0]);

    #[test]
    fn shapes_know_their_size() {
        assert_eq!(square3().rows(), 3);
        assert_eq!(square3().cols(), 3);
        assert_eq!(line(4).cols(), 4);
    }

    #[test]
    fn fits_stays_on_the_board_and_off_filled_cells() {
        let mut b = empty_board();
        assert!(fits(&b, line(4), 0, SIZE - 4));
        assert!(!fits(&b, line(4), 0, SIZE - 3));
        b[0][1] = RED;
        assert!(!fits(&b, line(2), 0, 0));
        assert!(fits(&b, line(2), 1, 0));
    }

    #[test]
    fn a_full_row_clears() {
        let mut b = empty_board();
        for x in 0..SIZE - 1 {
            b[3][x] = RED;
        }
        b[2][0] = Some([0, 0, 255]);
        let r = place(&mut b, dot(), 3, SIZE - 1).unwrap();
        assert_eq!(r.rows, [3]);
        assert!(r.cols.is_empty());
        assert!(b[3].iter().all(Option::is_none));
        assert_eq!(b[2][0], Some([0, 0, 255]));
    }

    #[test]
    fn a_row_and_a_column_clear_together() {
        let mut b = empty_board();
        for i in 0..SIZE {
            if i != 5 {
                b[5][i] = RED;
                b[i][5] = RED;
            }
        }
        let r = place(&mut b, dot(), 5, 5).unwrap();
        assert_eq!(r.rows, [5]);
        assert_eq!(r.cols, [5]);
        assert!(b.iter().all(|row| row.iter().all(Option::is_none)));
    }

    #[test]
    fn best_placement_prefers_clearing_a_line() {
        let mut b = empty_board();
        for x in 0..SIZE - 2 {
            b[6][x] = RED;
        }
        assert_eq!(best_placement(&b, line(2)), Some(Spot { row: 6, col: SIZE - 2, lines: 1 }));
    }

    #[test]
    fn best_placement_tucks_into_a_corner_on_an_empty_board() {
        let p = best_placement(&empty_board(), square3()).unwrap();
        assert_eq!(p.lines, 0);
        assert!((p.row == 0 || p.row == SIZE - 3) && (p.col == 0 || p.col == SIZE - 3));
    }

    #[test]
    fn nowhere_to_go() {
        let mut b = [[RED; SIZE]; SIZE];
        b[0][0] = None;
        assert_eq!(best_placement(&b, line(2)), None);
        assert!(fits_somewhere(&b, dot()));
        assert!(place(&mut b, line(2), 0, 0).is_none());
    }

    #[test]
    fn a_new_tray_always_has_something_that_fits_when_anything_can() {
        let mut b = [[RED; SIZE]; SIZE];
        b[4][4] = None;
        let mut rand = Rng::new(1);
        for _ in 0..50 {
            let tray = pick_shapes(&b, 3, &mut rand);
            assert!(tray.iter().any(|&i| fits_somewhere(&b, &SHAPES[i])));
        }
    }

    #[test]
    fn points_for_cells_and_lines() {
        assert_eq!(points(4, 0), 4);
        assert_eq!(points(1, 1), 11);
        assert_eq!(points(3, 2), 43);
    }
}
