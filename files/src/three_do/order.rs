//! The order in which the game holds a piece's primitives (`docs/files-gate.md`, "COB,
//! GAF and 3DO"), which the files gate judges.
//!
//! This file is not ported from Nanolathe; it is written for this crate from the files
//! gate's page.

use super::{ThreeDoObject, ThreeDoPrimitive};

/// A primitive's height: the sum of its vertices' y divided by their count, as C
/// divides integers. A primitive with no vertices (the game divides by zero) and an
/// index past the piece's vertices (it reads outside them) count as 0.
fn height(object: &ThreeDoObject, primitive: &ThreeDoPrimitive) -> i32 {
    let count = i32::try_from(primitive.vertex_indices.len()).unwrap_or(i32::MAX);
    if count == 0 {
        return 0;
    }
    let sum = primitive
        .vertex_indices
        .iter()
        .map(|&i| object.vertices.get(usize::from(i)).map_or(0, |v| v.y))
        .fold(0i32, i32::wrapping_add);
    sum.wrapping_div(count)
}

impl ThreeDoObject {
    /// The selection primitive and the primitives as the game holds them after loading.
    ///
    /// When the selection primitive is not -1 and the piece has primitives, the
    /// selection primitive and the first change places and the selection becomes 0. Then
    /// the primitives from the second on are bubble-sorted by height: each pass compares
    /// each primitive from the second to the one before last with the next and swaps
    /// them when the first is higher, until a pass swaps nothing.
    pub fn game_order(&self) -> (i32, Vec<ThreeDoPrimitive>) {
        let mut primitives = self.primitives.clone();
        let mut selection = self.selection;
        let chosen = usize::try_from(selection)
            .ok()
            .filter(|&at| at < primitives.len());
        if let Some(chosen) = chosen {
            primitives.swap(0, chosen);
            selection = 0;
        }
        let heights: Vec<i32> = primitives.iter().map(|p| height(self, p)).collect();
        let mut order: Vec<usize> = (0..primitives.len()).collect();
        loop {
            let mut swapped = false;
            for at in 1..order.len().saturating_sub(1) {
                let (Some(&a), Some(&b)) = (order.get(at), order.get(at + 1)) else {
                    continue;
                };
                let height_of = |n: usize| heights.get(n).copied().unwrap_or(0);
                if height_of(a) > height_of(b) {
                    order.swap(at, at + 1);
                    swapped = true;
                }
            }
            if !swapped {
                break;
            }
        }
        let sorted = order
            .iter()
            .filter_map(|&n| primitives.get(n).cloned())
            .collect();
        (selection, sorted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::three_do::ThreeDoVertex;

    fn object(ys: &[i32], faces: &[&[u16]], selection: i32) -> ThreeDoObject {
        ThreeDoObject {
            selection,
            vertices: ys
                .iter()
                .map(|&y| ThreeDoVertex { x: 0, y, z: 0 })
                .collect(),
            primitives: faces
                .iter()
                .enumerate()
                .map(|(n, face)| ThreeDoPrimitive {
                    color_index: n as u32,
                    vertex_indices: face.to_vec(),
                    ..ThreeDoPrimitive::default()
                })
                .collect(),
            ..ThreeDoObject::default()
        }
    }

    fn colours(primitives: &[ThreeDoPrimitive]) -> Vec<u32> {
        primitives.iter().map(|p| p.color_index).collect()
    }

    #[test]
    fn the_first_primitive_never_moves_in_the_sort() {
        let piece = object(&[9, 3, 1], &[&[0], &[1], &[2]], -1);
        assert_eq!(colours(&piece.game_order().1), vec![0, 2, 1]);
    }

    #[test]
    fn the_selection_primitive_changes_places_with_the_first() {
        let piece = object(&[1, 2, 3], &[&[0], &[1], &[2]], 2);
        let (selection, primitives) = piece.game_order();
        assert_eq!(selection, 0);
        // Swapped to [2, 1, 0], then the second and third sort by height (2 and 1).
        assert_eq!(colours(&primitives), vec![2, 0, 1]);
    }

    #[test]
    fn a_selection_on_a_piece_without_primitives_stays() {
        let piece = object(&[], &[], 1);
        assert_eq!(piece.game_order(), (1, vec![]));
    }

    #[test]
    fn a_height_is_an_average_truncated_toward_zero() {
        // -1 and 0 average -0.5, which is as high as 0.
        let piece = object(&[-1, 0, 0], &[&[2], &[0, 1], &[2]], -1);
        assert_eq!(colours(&piece.game_order().1), vec![0, 1, 2]);
    }
}
