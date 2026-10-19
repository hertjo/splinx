//! A line diff for the file-edit views of tool calls.

/// One line of a unified diff.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line<'a> {
    Same(&'a str),
    Removed(&'a str),
    Added(&'a str),
}

/// Lines compared with a longest-common-subsequence table at most this big (cells); larger edits
/// show as the old lines removed and the new ones added.
const MAX_CELLS: usize = 4_000_000;

/// The lines of `old` and `new` as a unified diff, in order.
pub fn lines<'a>(old: &'a str, new: &'a str) -> Vec<Line<'a>> {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    // Common head and tail first: an edit usually touches a few lines of a long file.
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (am, bm) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    let mut out: Vec<Line> = a[..head].iter().map(|l| Line::Same(l)).collect();
    if am.len().saturating_mul(bm.len()) > MAX_CELLS {
        out.extend(am.iter().map(|l| Line::Removed(l)));
        out.extend(bm.iter().map(|l| Line::Added(l)));
    } else {
        // lcs[i][j]: the common subsequence of am[i..] and bm[j..].
        let w = bm.len() + 1;
        let mut lcs = vec![0u32; (am.len() + 1) * w];
        for i in (0..am.len()).rev() {
            for j in (0..bm.len()).rev() {
                lcs[i * w + j] = if am[i] == bm[j] { lcs[(i + 1) * w + j + 1] + 1 } else { lcs[(i + 1) * w + j].max(lcs[i * w + j + 1]) };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < am.len() || j < bm.len() {
            if i < am.len() && j < bm.len() && am[i] == bm[j] {
                out.push(Line::Same(am[i]));
                i += 1;
                j += 1;
            } else if i < am.len() && (j == bm.len() || lcs[(i + 1) * w + j] >= lcs[i * w + j + 1]) {
                // Removed lines before the added ones that replace them, as unified diffs show.
                out.push(Line::Removed(am[i]));
                i += 1;
            } else if j < bm.len() {
                out.push(Line::Added(bm[j]));
                j += 1;
            }
        }
    }
    out.extend(a[a.len() - tail..].iter().map(|l| Line::Same(l)));
    out
}

/// Lines added and removed.
pub fn counts(lines: &[Line]) -> (usize, usize) {
    lines.iter().fold((0, 0), |(a, r), l| match l {
        Line::Added(_) => (a + 1, r),
        Line::Removed(_) => (a, r + 1),
        Line::Same(_) => (a, r),
    })
}

/// The changed lines with `context` unchanged lines around each change; `None` marks a gap.
pub fn hunks<'a>(lines: &[Line<'a>], context: usize) -> Vec<Option<Line<'a>>> {
    let changed: Vec<bool> = lines.iter().map(|l| !matches!(l, Line::Same(_))).collect();
    let keep: Vec<bool> =
        (0..lines.len()).map(|i| changed[i.saturating_sub(context)..(i + context + 1).min(lines.len())].iter().any(|c| *c)).collect();
    let mut out = vec![];
    let mut gap = false;
    for (l, k) in lines.iter().zip(keep) {
        if k {
            if gap && !out.is_empty() {
                out.push(None);
            }
            gap = false;
            out.push(Some(*l));
        } else {
            gap = true;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use Line::*;

    #[test]
    fn an_edit_shows_as_removed_and_added_lines() {
        let d = lines("a\nb\nc\nd\n", "a\nB\nc\nd\ne\n");
        assert_eq!(d, [Same("a"), Removed("b"), Added("B"), Same("c"), Same("d"), Added("e")]);
        assert_eq!(counts(&d), (2, 1));
        assert_eq!(lines("", "x"), [Added("x")]);
        assert_eq!(lines("x", ""), [Removed("x")]);
        assert_eq!(lines("same", "same"), [Same("same")]);
    }

    #[test]
    fn hunks_keep_context_around_changes() {
        let old: String = (0..20).map(|i| format!("{i}\n")).collect();
        let new = old.replace("3\n", "three\n").replace("15\n", "fifteen\n");
        let h = hunks(&lines(&old, &new), 1);
        assert_eq!(h.iter().filter(|l| l.is_none()).count(), 1, "one gap between the two changes");
        assert_eq!(h.first(), Some(&Some(Same("2"))));
        assert_eq!(h.last(), Some(&Some(Same("16"))));
    }

    #[test]
    fn huge_edits_fall_back_to_old_then_new() {
        let old: String = (0..3000).map(|i| format!("a{i}\n")).collect();
        let new: String = (0..3000).map(|i| format!("b{i}\n")).collect();
        let d = lines(&old, &new);
        assert_eq!(counts(&d), (3000, 3000));
    }
}
