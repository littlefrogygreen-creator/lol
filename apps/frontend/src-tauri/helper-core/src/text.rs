//! Text helpers for noisy OCR output (mainly Traditional Chinese chat lines).

/// True for CJK ideographs (the characters champion names are made of in zh clients).
pub fn is_cjk(c: char) -> bool {
    matches!(c as u32,
        0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x2FA1F)
        || is_hangul(c)
        || is_kana(c)
}

pub fn is_hangul(c: char) -> bool {
    matches!(c as u32, 0xAC00..=0xD7AF)
}

pub fn is_kana(c: char) -> bool {
    matches!(c as u32, 0x3040..=0x30FF)
}

/// Characters that Windows OCR commonly confuses in LoL chat, mapped to the intended one.
fn fix_confusable(c: char) -> char {
    match c {
        '閁' | '閄' | '闪' => '閃',
        '现' | '見' => '現',
        '己' | '巳' => '已',
        '：' | '∶' => ':',
        '（' => '(',
        '）' => ')',
        '［' | '【' => '[',
        '］' | '】' => ']',
        _ => c,
    }
}

/// Normalise an OCR line: full-width ASCII -> half-width, fix common confusions,
/// drop all whitespace (Windows OCR puts spaces between every CJK character)
/// and lower-case ASCII.
pub fn normalize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let c = match c as u32 {
            0xFF01..=0xFF5E => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
            0x3000 => ' ',
            _ => c,
        };
        let c = fix_confusable(c);
        if c.is_whitespace() {
            continue;
        }
        out.extend(c.to_lowercase());
    }
    out
}

/// Normalise a champion name for matching (same rules as chat text).
pub fn normalize_name(s: &str) -> String {
    normalize(s)
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Keep only CJK characters.
pub fn cjk_only(s: &str) -> String {
    s.chars().filter(|c| is_cjk(*c)).collect()
}

/// Keep only ASCII letters/digits (for Latin-script clients).
pub fn latin_only(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

/// Length of the longest common subsequence of two char slices.
pub fn lcs(a: &[char], b: &[char]) -> usize {
    if a.is_empty() || b.is_empty() {
        return 0;
    }
    let mut prev = vec![0usize; b.len() + 1];
    let mut cur = vec![0usize; b.len() + 1];
    for &ca in a {
        for (j, &cb) in b.iter().enumerate() {
            cur[j + 1] = if ca == cb {
                prev[j] + 1
            } else {
                cur[j].max(prev[j + 1])
            };
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// Levenshtein distance between two char slices.
pub fn levenshtein(a: &[char], b: &[char]) -> usize {
    if a.is_empty() {
        return b.len();
    }
    if b.is_empty() {
        return a.len();
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0usize; b.len() + 1];
    for (i, &ca) in a.iter().enumerate() {
        cur[0] = i + 1;
        for (j, &cb) in b.iter().enumerate() {
            let cost = if ca == cb { 0 } else { 1 };
            cur[j + 1] = (prev[j] + cost).min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// Similarity in [0,1] based on Levenshtein distance.
pub fn similarity(a: &str, b: &str) -> f64 {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let max = a.len().max(b.len());
    if max == 0 {
        return 1.0;
    }
    1.0 - levenshtein(&a, &b) as f64 / max as f64
}

/// Fix digits that OCR often reads as letters, only inside time-like tokens.
pub fn fix_digits(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'o' | 'O' => '0',
            'l' | 'I' | '|' | 'i' => '1',
            's' | 'S' => '5',
            'B' => '8',
            '：' | '.' => ':',
            _ => c,
        })
        .collect()
}

/// Find all `m:ss` / `mm:ss` times in a string, returned as seconds with their char index.
pub fn find_times(s: &str) -> Vec<(usize, f64)> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == ':' {
            // digits before
            let mut a = i;
            while a > 0 && chars[a - 1].is_ascii_digit() && i - (a - 1) <= 2 {
                a -= 1;
            }
            let b_end = (i + 1..chars.len().min(i + 3))
                .take_while(|&k| chars[k].is_ascii_digit())
                .last();
            if a < i {
                if let Some(be) = b_end {
                    if be == i + 2 {
                        let m: String = chars[a..i].iter().collect();
                        let sec: String = chars[i + 1..=be].iter().collect();
                        if let (Ok(m), Ok(sec)) = (m.parse::<u32>(), sec.parse::<u32>()) {
                            if sec < 60 && m < 100 {
                                out.push((a, (m * 60 + sec) as f64));
                            }
                        }
                    }
                }
            }
        }
        i += 1;
    }
    out
}

pub fn format_mmss(secs: f64) -> String {
    let s = secs.max(0.0).round() as i64;
    format!("{}:{:02}", s / 60, s % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_spaced_cjk() {
        assert_eq!(normalize("宿 已 用 閁 現"), "宿已用閃現");
        assert_eq!(normalize("Dondo （凱莎）："), "dondo(凱莎):");
    }

    #[test]
    fn lcs_works() {
        let a: Vec<char> = "艾妮維亞".chars().collect();
        let b: Vec<char> = "妮亞".chars().collect();
        assert_eq!(lcs(&a, &b), 2);
    }

    #[test]
    fn finds_times() {
        assert_eq!(find_times("閃現12:34"), vec![(2, 754.0)]);
        assert_eq!(find_times("[05:37]abc"), vec![(1, 337.0)]);
        assert!(find_times("等E:3秒").is_empty());
    }
}
