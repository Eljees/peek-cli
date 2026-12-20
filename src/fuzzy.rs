//! Subsequence matching and ranking for file paths.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    pub path: String,
    pub score: i32,
}

fn fold(ch: char) -> char {
    ch.to_ascii_lowercase()
}

/// Score `candidate` against `query` as a case-insensitive subsequence.
///
/// Matching characters earn a point each, with bonuses for consecutive
/// characters and for matches at path or word boundaries. Returns `None`
/// when the query is not a subsequence of the candidate.
pub fn score(query: &str, candidate: &str) -> Option<i32> {
    let q: Vec<char> = query.chars().map(fold).collect();
    if q.is_empty() {
        return Some(0);
    }
    let c: Vec<char> = candidate.chars().map(fold).collect();
    let mut qi = 0usize;
    let mut total = 0i32;
    let mut prev: Option<usize> = None;
    for (i, ch) in c.iter().enumerate() {
        if qi == q.len() {
            break;
        }
        if *ch != q[qi] {
            continue;
        }
        let mut gain = 1;
        if i > 0 && prev == Some(i - 1) {
            gain += 8;
        }
        let boundary = i == 0 || matches!(c[i - 1], '/' | '\\' | '_' | '-' | '.' | ' ');
        if boundary {
            gain += 10;
        }
        total += gain;
        prev = Some(i);
        qi += 1;
    }
    if qi == q.len() {
        Some(total)
    } else {
        None
    }
}

/// Return the ranked subset of `candidates` that match `query`.
///
/// Ties are broken by shorter path first, then lexicographically, so the
/// output is deterministic for scripts.
pub fn rank(query: &str, candidates: &[String]) -> Vec<Match> {
    let mut out: Vec<Match> = candidates
        .iter()
        .filter_map(|path| {
            score(query, path).map(|score| Match {
                path: path.clone(),
                score,
            })
        })
        .collect();
    out.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.path.len().cmp(&b.path.len()))
            .then_with(|| a.path.cmp(&b.path))
    });
    out
}

/// Character indices of `candidate` that matched `query`, for highlighting.
pub fn matched_positions(query: &str, candidate: &str) -> Vec<usize> {
    let q: Vec<char> = query.chars().map(fold).collect();
    if q.is_empty() {
        return Vec::new();
    }
    let mut qi = 0usize;
    let mut out = Vec::new();
    for (i, ch) in candidate.chars().map(fold).enumerate() {
        if qi < q.len() && ch == q[qi] {
            out.push(i);
            qi += 1;
        }
    }
    if qi == q.len() {
        out
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_subsequences_case_insensitively() {
        assert!(score("MRS", "src/main.rs").is_some());
        assert!(score("srcmain", "src/Main.rs").is_some());
        assert_eq!(score("xyz", "src/main.rs"), None);
    }

    #[test]
    fn prefilters_non_matches() {
        assert_eq!(score("zzz", "src/main.rs"), None);
        assert_eq!(score("", "anything"), Some(0));
    }

    #[test]
    fn rewards_boundaries_and_consecutive_runs() {
        let boundary = score("m", "src/main.rs").unwrap();
        let inner = score("a", "src/main.rs").unwrap();
        assert!(boundary > inner);

        let consecutive = score("main", "src/main.rs").unwrap();
        let scattered = score("mrs", "src/main.rs").unwrap();
        assert!(consecutive > scattered);
    }

    #[test]
    fn rank_orders_by_score_then_short_path() {
        let files = vec![
            "src/very/deep/main.rs".to_string(),
            "main.rs".to_string(),
            "src/render.rs".to_string(),
        ];
        let ranked = rank("main", &files);
        assert_eq!(ranked[0].path, "main.rs");
        assert_eq!(ranked.len(), 2);
    }

    #[test]
    fn matched_positions_cover_the_query() {
        assert_eq!(matched_positions("mr", "main.rs"), vec![0, 5]);
        assert!(matched_positions("zz", "main.rs").is_empty());
        assert!(matched_positions("", "main.rs").is_empty());
    }
}
