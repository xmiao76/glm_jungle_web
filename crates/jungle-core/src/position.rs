use crate::tables::Tables;
use serde::{Deserialize, Serialize};

pub const BLUE: u8 = 1;
pub const RED: u8 = 2;
/// Side that moves first unless the host says otherwise.
pub const DEFAULT_FIRST: u8 = RED;
pub const RAT: u8 = 1;
pub const TIGER: u8 = 6;
pub const LION: u8 = 7;
pub const ELEPHANT: u8 = 8;
pub const SQ: usize = 63;
pub const DEN: [usize; 3] = [0, 3, 59];
pub const NAMES: [&str; 9] = [
    "", "Rat", "Cat", "Dog", "Wolf", "Leopard", "Tiger", "Lion", "Elephant",
];
pub const CHARS: [&str; 9] = ["", "鼠", "猫", "狗", "狼", "豹", "虎", "狮", "象"];
pub const TERRAIN: [u8; SQ] = [
    0, 0, 2, 4, 2, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 1, 1, 0, 0, 1, 1, 0,
    1, 1, 0, 0, 1, 1, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 0, 0, 3, 5, 3, 0, 0,
];
pub const DIRS: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
pub type Pieces = Vec<[u8; 4]>;
pub fn pt(code: u8) -> u8 {
    if code == 0 { 0 } else { (code - 1) % 8 + 1 }
}
pub fn owner(code: u8) -> u8 {
    if code == 0 {
        0
    } else if code <= 8 {
        BLUE
    } else {
        RED
    }
}
pub fn other(side: u8) -> u8 {
    3 - side
}
pub fn water(sq: usize) -> bool {
    TERRAIN[sq] == 1
}
pub fn trap(sq: usize) -> u8 {
    match TERRAIN[sq] {
        2 => BLUE,
        3 => RED,
        _ => 0,
    }
}
pub fn from(mv: i32) -> usize {
    (mv & 63) as usize
}
pub fn to(mv: i32) -> usize {
    ((mv >> 6) & 63) as usize
}
pub fn cap(mv: i32) -> u8 {
    (mv >> 12) as u8
}
pub fn encode(f: usize, t: usize, c: u8) -> i32 {
    (f | t << 6 | (c as usize) << 12) as i32
}
pub fn neighbor(sq: usize, dr: i32, dc: i32) -> Option<usize> {
    let r = sq as i32 / 7 + dr;
    let c = sq as i32 % 7 + dc;
    if (0..9).contains(&r) && (0..7).contains(&c) {
        Some((r * 7 + c) as usize)
    } else {
        None
    }
}
/// The rank a piece fights with on `square`: zero while it stands on a trap that its
/// owner does not own. Friendly traps change nothing.
pub fn effective_rank(code: u8, square: usize) -> u8 {
    let trap_owner = trap(square);
    if trap_owner != 0 && trap_owner != owner(code) {
        0
    } else {
        pt(code)
    }
}
/// Whether the piece `attacker` standing on `from` may capture `defender` standing on `to`.
/// Both pieces are compared where they stand, before anything moves.
pub fn capture(attacker: u8, from: usize, defender: u8, to: usize) -> bool {
    // A capture never crosses the boundary between water and land, in either direction.
    if water(from) != water(to) {
        return false;
    }
    let attack = pt(attacker);
    let defense = pt(defender);
    let attack_rank = effective_rank(attacker, from);
    let defense_rank = effective_rank(defender, to);
    // A trapped attacker (rank zero) cannot capture a defender that still has a rank.
    if attack_rank == 0 {
        return defense_rank == 0;
    }
    if attack == RAT && defense == ELEPHANT {
        return true;
    }
    if attack == ELEPHANT && defense == RAT {
        return defense_rank == 0;
    }
    attack_rank >= defense_rank
}
/// Sorts encoded moves by source square, then destination square: the order the Arena
/// contract uses for legal-move lists. An encoded move keeps the source in its low 6 bits
/// and the destination in the next 6, so the squares swap places to form the sort key.
fn sort_by_squares(moves: &mut [i32]) {
    fn key(mv: i32) -> i32 {
        (mv & 63) << 6 | (mv >> 6) & 63
    }
    for i in 1..moves.len() {
        let mv = moves[i];
        let mut j = i;
        while j > 0 && key(moves[j - 1]) > key(mv) {
            moves[j] = moves[j - 1];
            j -= 1;
        }
        moves[j] = mv;
    }
}
/// Replaces the entry `from` with `to` in a side's piece list and restores its sort order.
/// Piece lists always stay sorted by square, so a position does not depend on the order
/// in which its moves were made and `make` is exactly undone by `undo`.
fn relocate(list: &mut [usize], from: usize, to: usize) {
    let mut index = list
        .iter()
        .position(|&square| square == from)
        .expect("a moved piece is listed on its square");
    list[index] = to;
    while index > 0 && list[index - 1] > list[index] {
        list.swap(index - 1, index);
        index -= 1;
    }
    while index + 1 < list.len() && list[index] > list[index + 1] {
        list.swap(index, index + 1);
        index += 1;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct HashPair {
    pub hi: i32,
    pub lo: i32,
}
impl HashPair {
    pub fn key(self) -> u64 {
        ((self.hi as u32 as u64) << 32) | self.lo as u32 as u64
    }
}

/// `Serialize` and `Deserialize` serve the v2 shell, which exchanges the engine's reply
/// as JSON.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Move {
    pub from_row: u8,
    pub from_col: u8,
    pub to_row: u8,
    pub to_col: u8,
}
impl Move {
    pub fn decode(m: i32) -> Self {
        Self {
            from_row: (from(m) / 7) as u8,
            from_col: (from(m) % 7) as u8,
            to_row: (to(m) / 7) as u8,
            to_col: (to(m) % 7) as u8,
        }
    }
    pub fn squares(self) -> (usize, usize) {
        (
            self.from_row as usize * 7 + self.from_col as usize,
            self.to_row as usize * 7 + self.to_col as usize,
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Position {
    pub grid: [u8; SQ],
    pub squares: [[usize; 8]; 3],
    pub count: [usize; 3],
    pub mat: [i32; 3],
    pub pst: [i32; 3],
    pub hash: HashPair,
    pub side: u8,
}
/// The sixteen opening pieces as `[animal, side, row, column]`, listed in board order.
/// Sides and animals are the canonical codes; index a square as `row * 7 + column`.
pub fn opening_pieces() -> Pieces {
    vec![
        [7, BLUE, 0, 0],
        [6, BLUE, 0, 6],
        [3, BLUE, 1, 1],
        [2, BLUE, 1, 5],
        [1, BLUE, 2, 0],
        [5, BLUE, 2, 2],
        [4, BLUE, 2, 4],
        [8, BLUE, 2, 6],
        [8, RED, 6, 0],
        [4, RED, 6, 2],
        [5, RED, 6, 4],
        [1, RED, 6, 6],
        [2, RED, 7, 1],
        [3, RED, 7, 5],
        [6, RED, 8, 0],
        [7, RED, 8, 6],
    ]
}
impl Position {
    /// The opening position with the default first mover to play.
    pub fn initial(t: &Tables) -> Self {
        Self::opening(DEFAULT_FIRST, t)
    }
    /// The opening position with `first` to play. The board itself never changes.
    pub fn opening(first: u8, t: &Tables) -> Self {
        let first = if first == BLUE { BLUE } else { RED };
        Self::from_pieces(&opening_pieces(), first, t).unwrap_or_else(|problem| {
            unreachable!("the opening is a valid position: {problem}")
        })
    }
    pub fn from_pieces(pieces: &[[u8; 4]], side: u8, t: &Tables) -> Result<Self, String> {
        if side != BLUE && side != RED {
            return Err("Invalid side to move".into());
        }
        let mut p = Self {
            grid: [0; SQ],
            squares: [[0; 8]; 3],
            count: [0; 3],
            mat: [0; 3],
            pst: [0; 3],
            hash: HashPair::default(),
            side,
        };
        for &[piece, player, r, c] in pieces {
            if !(1..=8).contains(&piece) || !(1..=2).contains(&player) || r >= 9 || c >= 7 {
                return Err("Invalid piece tuple".into());
            }
            let s = player as usize;
            let sq = r as usize * 7 + c as usize;
            if p.grid[sq] != 0 || p.count[s] >= 8 {
                return Err("Overlapping pieces or more than eight pieces per side".into());
            }
            p.grid[sq] = piece + (player - 1) * 8;
            p.count[s] += 1;
        }
        p.count = [0; 3];
        for sq in 0..SQ {
            let c = p.grid[sq] as usize;
            if c == 0 {
                continue;
            }
            let s = owner(c as u8) as usize;
            p.squares[s][p.count[s]] = sq;
            p.count[s] += 1;
            p.mat[s] += t.value[c];
            p.pst[s] += t.pst[c * SQ + sq];
            p.hash.hi ^= t.zhi[sq * 17 + c];
            p.hash.lo ^= t.zlo[sq * 17 + c];
        }
        if side == BLUE {
            p.hash.hi ^= t.side_key.hi;
            p.hash.lo ^= t.side_key.lo
        }
        Ok(p)
    }
    pub fn pieces(&self) -> Pieces {
        (0..SQ)
            .filter_map(|s| {
                let c = self.grid[s];
                if c == 0 {
                    None
                } else {
                    Some([pt(c), owner(c), (s / 7) as u8, (s % 7) as u8])
                }
            })
            .collect()
    }
    /// Every legal move for `side` as an encoded move, sorted by source then destination
    /// square. This is the order the Arena contract uses for its legal-move lists.
    pub fn moves(&self, side: u8, t: &Tables) -> Vec<i32> {
        let mut out = [0; 80];
        let n = self.generate(&mut out, side, t, false);
        let mut moves = out[..n].to_vec();
        sort_by_squares(&mut moves);
        moves
    }
    pub fn generate(&self, out: &mut [i32; 80], side: u8, t: &Tables, noisy: bool) -> usize {
        let mut n = 0;
        for &sq in &self.squares[side as usize][..self.count[side as usize]] {
            let code = self.grid[sq];
            let piece = pt(code);
            for &nsq in &t.neighbors[sq] {
                if nsq == DEN[side as usize] || (water(nsq) && piece != RAT) {
                    continue;
                }
                let target = self.grid[nsq];
                if (target == 0 && (!noisy || nsq == DEN[other(side) as usize]))
                    || (target != 0 && owner(target) != side && capture(code, sq, target, nsq))
                {
                    out[n] = encode(sq, nsq, target);
                    n += 1;
                }
            }
            if piece == LION || piece == TIGER {
                for jump in &t.jumps[sq] {
                    if jump.lane.len() > if piece == LION { 3 } else { 2 }
                        || jump.land == DEN[side as usize]
                        || jump.lane.iter().any(|&s| pt(self.grid[s]) == RAT)
                    {
                        continue;
                    }
                    let target = self.grid[jump.land];
                    if (target == 0 && !noisy)
                        || (target != 0
                            && owner(target) != side
                            && capture(code, sq, target, jump.land))
                    {
                        out[n] = encode(sq, jump.land, target);
                        n += 1;
                    }
                }
            }
        }
        n
    }
    pub fn winner(&self) -> u8 {
        if owner(self.grid[DEN[2]]) == BLUE {
            return BLUE;
        }
        if owner(self.grid[DEN[1]]) == RED {
            return RED;
        }
        // Rules-engine precedence also handles an empty custom position.
        if self.count[1] == 0 {
            return RED;
        }
        if self.count[2] == 0 {
            return BLUE;
        }
        0
    }
    pub fn make(&mut self, mv: i32, t: &Tables) {
        let f = from(mv);
        let d = to(mv);
        let captured = cap(mv) as usize;
        let code = self.grid[f] as usize;
        let s = owner(code as u8) as usize;
        let o = 3 - s;
        self.grid[f] = 0;
        self.grid[d] = code as u8;
        relocate(&mut self.squares[s][..self.count[s]], f, d);
        self.pst[s] += t.pst[code * SQ + d] - t.pst[code * SQ + f];
        if captured != 0 {
            let list = &mut self.squares[o][..self.count[o]];
            let i = list.iter().position(|&sq| sq == d).unwrap();
            list.copy_within(i + 1..self.count[o], i);
            self.count[o] -= 1;
            // Clear the slot freed at the end so a position equals one rebuilt from scratch.
            self.squares[o][self.count[o]] = 0;
            self.mat[o] -= t.value[captured];
            self.pst[o] -= t.pst[captured * SQ + d];
            self.hash.hi ^= t.zhi[d * 17 + captured];
            self.hash.lo ^= t.zlo[d * 17 + captured];
        }
        self.hash.hi ^= t.zhi[f * 17 + code] ^ t.zhi[d * 17 + code] ^ t.side_key.hi;
        self.hash.lo ^= t.zlo[f * 17 + code] ^ t.zlo[d * 17 + code] ^ t.side_key.lo;
        self.side = other(self.side);
    }
    pub fn undo(&mut self, mv: i32, t: &Tables) {
        let f = from(mv);
        let d = to(mv);
        let captured = cap(mv) as usize;
        let code = self.grid[d] as usize;
        let s = owner(code as u8) as usize;
        let o = 3 - s;
        self.grid[f] = code as u8;
        self.grid[d] = captured as u8;
        relocate(&mut self.squares[s][..self.count[s]], d, f);
        self.pst[s] += t.pst[code * SQ + f] - t.pst[code * SQ + d];
        if captured != 0 {
            // Put the restored piece back at its sorted place in its side's list.
            let i = self.squares[o][..self.count[o]]
                .iter()
                .position(|&sq| sq > d)
                .unwrap_or(self.count[o]);
            self.squares[o].copy_within(i..self.count[o], i + 1);
            self.squares[o][i] = d;
            self.count[o] += 1;
            self.mat[o] += t.value[captured];
            self.pst[o] += t.pst[captured * SQ + d];
            self.hash.hi ^= t.zhi[d * 17 + captured];
            self.hash.lo ^= t.zlo[d * 17 + captured];
        }
        self.hash.hi ^= t.zhi[f * 17 + code] ^ t.zhi[d * 17 + code] ^ t.side_key.hi;
        self.hash.lo ^= t.zlo[f * 17 + code] ^ t.zlo[d * 17 + code] ^ t.side_key.lo;
        self.side = other(self.side);
    }
    pub fn null_move(&mut self, t: &Tables) {
        self.side = other(self.side);
        self.hash.hi ^= t.side_key.hi;
        self.hash.lo ^= t.side_key.lo;
    }
}
