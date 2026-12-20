//! Mandarin for the Kokoro voices: Chinese text → the phonemes the voices were trained on, the
//! way Kokoro's own tool does it (misaki zh, Apache-2.0): jieba (MIT) splits the text into words,
//! pypinyin (MIT) gives each word's pinyin with tones, and misaki turns each syllable into
//! phonemes. Their data (word list, readings, and every syllable's phonemes, made by misaki
//! itself) comes from tools/make-zh-g2p.py; this file follows their code step by step, so the
//! app says each verse as Kokoro would (tools/check-zh-g2p.py compares the two on every verse).

use std::collections::HashMap;

/// jieba's value for a state or step that can't happen.
const MIN_FLOAT: f64 = -3.14e100;
const STATES: [u8; 4] = [b'B', b'M', b'E', b'S'];

fn state(c: u8) -> usize {
    match c {
        b'B' => 0,
        b'M' => 1,
        b'E' => 2,
        _ => 3,
    }
}

/// The states each state may follow (jieba's PrevStatus).
fn prev(s: usize) -> [usize; 2] {
    match s {
        0 => [2, 3], // B after E or S
        1 => [1, 0], // M after M or B
        2 => [0, 1], // E after B or M
        _ => [3, 2], // S after S or E
    }
}

/// A sorted list of words held in one string: exact and prefix look-ups by binary search.
struct Sorted {
    text: String,
    spans: Vec<(u32, u32)>,
}

impl Sorted {
    fn word(&self, i: usize) -> &str {
        let (a, b) = self.spans[i];
        &self.text[a as usize..b as usize]
    }

    fn lower_bound(&self, key: &str) -> usize {
        let (mut lo, mut hi) = (0, self.spans.len());
        while lo < hi {
            let mid = (lo + hi) / 2;
            if self.word(mid) < key { lo = mid + 1 } else { hi = mid }
        }
        lo
    }

    fn find(&self, key: &str) -> Option<usize> {
        let i = self.lower_bound(key);
        (i < self.spans.len() && self.word(i) == key).then_some(i)
    }

    /// Is `key` a word, or the start of one?
    fn starts(&self, key: &str) -> bool {
        let i = self.lower_bound(key);
        i < self.spans.len() && self.word(i).starts_with(key)
    }
}

/// The Mandarin pronunciation data, loaded from zh-g2p.txt.
pub struct Zh {
    syllables: Vec<String>,
    chars: HashMap<char, u16>,
    phrases: Sorted,
    phrase_syllables: Vec<Vec<u16>>,
    words: Sorted,
    freq: Vec<u64>,
    log_total: f64,
    start: [f64; 4],
    trans: [[f64; 4]; 4],
    emit: [HashMap<char, f64>; 4],
}

fn bad(what: &str) -> crate::Error {
    crate::Error::Format(format!("Mandarin data: {what}"))
}

impl Zh {
    pub fn parse(bytes: &[u8]) -> Result<Self, crate::Error> {
        let text = std::str::from_utf8(bytes).map_err(|_| bad("not UTF-8"))?;
        let mut lines = text.split('\n');
        let mut next = || lines.next().ok_or_else(|| bad("ends too soon"));
        if next()? != "BSR-ZH-G2P 1" {
            return Err(bad("unknown format"));
        }
        next()?; // the sources
        let count = |line: &str, name: &str| -> Result<usize, crate::Error> {
            let mut f = line.split(' ');
            if f.next() != Some(name) {
                return Err(bad(&format!("expected {name}")));
            }
            f.next().and_then(|n| n.parse().ok()).ok_or_else(|| bad(name))
        };
        let n = count(next()?, "syllables")?;
        let mut syllables = Vec::with_capacity(n);
        for _ in 0..n {
            syllables.push(next()?.to_string());
        }
        let n = count(next()?, "chars")?;
        let mut chars = HashMap::with_capacity(n);
        for _ in 0..n {
            let (c, s) = next()?.split_once('\t').ok_or_else(|| bad("chars"))?;
            let c = c.chars().next().ok_or_else(|| bad("chars"))?;
            chars.insert(c, s.parse().map_err(|_| bad("chars"))?);
        }
        let n = count(next()?, "phrases")?;
        let mut ptext = String::new();
        let mut pspans = Vec::with_capacity(n);
        let mut phrase_syllables = Vec::with_capacity(n);
        for _ in 0..n {
            let (p, s) = next()?.split_once('\t').ok_or_else(|| bad("phrases"))?;
            let a = ptext.len() as u32;
            ptext.push_str(p);
            pspans.push((a, ptext.len() as u32));
            phrase_syllables.push(s.split(',').map(|x| x.parse().map_err(|_| bad("phrases"))).collect::<Result<_, _>>()?);
        }
        let head = next()?;
        let n = count(head, "words")?;
        let total: u64 = head.split(' ').nth(2).and_then(|t| t.parse().ok()).ok_or_else(|| bad("words total"))?;
        let mut wtext = String::new();
        let mut wspans = Vec::with_capacity(n);
        let mut freq = Vec::with_capacity(n);
        for _ in 0..n {
            let (w, f) = next()?.split_once('\t').ok_or_else(|| bad("words"))?;
            let a = wtext.len() as u32;
            wtext.push_str(w);
            wspans.push((a, wtext.len() as u32));
            freq.push(f.parse().map_err(|_| bad("words"))?);
        }
        let floats = |s: &str| s.parse::<f64>().map_err(|_| bad("numbers"));
        let line = next()?;
        let mut start = [0.0; 4];
        let mut f = line.split(' ');
        if f.next() != Some("start") {
            return Err(bad("expected start"));
        }
        for v in start.iter_mut() {
            *v = floats(f.next().ok_or_else(|| bad("start"))?)?;
        }
        let mut trans = [[MIN_FLOAT; 4]; 4];
        for _ in 0..4 {
            let line = next()?;
            let mut f = line.split(' ');
            if f.next() != Some("trans") {
                return Err(bad("expected trans"));
            }
            let from = state(*f.next().and_then(|s| s.as_bytes().first()).ok_or_else(|| bad("trans"))?);
            for kv in f {
                let (to, p) = kv.split_once(':').ok_or_else(|| bad("trans"))?;
                trans[from][state(to.as_bytes()[0])] = floats(p)?;
            }
        }
        let mut emit: [HashMap<char, f64>; 4] = Default::default();
        for _ in 0..4 {
            let line = next()?;
            let f: Vec<&str> = line.split(' ').collect();
            if f.len() != 3 || f[0] != "emit" {
                return Err(bad("expected emit"));
            }
            let s = state(f[1].as_bytes()[0]);
            let n: usize = f[2].parse().map_err(|_| bad("emit"))?;
            let map = &mut emit[s];
            map.reserve(n);
            for _ in 0..n {
                let (c, p) = next()?.split_once('\t').ok_or_else(|| bad("emit"))?;
                map.insert(c.chars().next().ok_or_else(|| bad("emit"))?, floats(p)?);
            }
        }
        if next()? != "end" {
            return Err(bad("expected end"));
        }
        Ok(Zh {
            syllables,
            chars,
            phrases: Sorted { text: ptext, spans: pspans },
            phrase_syllables,
            words: Sorted { text: wtext, spans: wspans },
            freq,
            log_total: (total as f64).ln(),
            start,
            trans,
            emit,
        })
    }

    fn word_freq(&self, w: &str) -> u64 {
        self.words.find(w).map_or(0, |i| self.freq[i])
    }

    // ---------- jieba: words ----------

    /// jieba.lcut(text) for a run of Chinese characters (as misaki gives it).
    pub fn words(&self, text: &str) -> Vec<String> {
        // jieba's own blocks: [一-鿕]+ is cut; anything else goes one character at a time.
        let mut out = Vec::new();
        let mut run = String::new();
        for c in text.chars() {
            if ('\u{4E00}'..='\u{9FD5}').contains(&c) {
                run.push(c);
            } else {
                if !run.is_empty() {
                    self.cut_dag(&std::mem::take(&mut run), &mut out);
                }
                if !c.is_whitespace() {
                    out.push(c.to_string());
                }
            }
        }
        if !run.is_empty() {
            self.cut_dag(&run, &mut out);
        }
        out
    }

    fn cut_dag(&self, sentence: &str, out: &mut Vec<String>) {
        let chars: Vec<char> = sentence.chars().collect();
        let n = chars.len();
        let s = |a: usize, b: usize| -> String { chars[a..b].iter().collect() };
        // The word graph: from each character, where a known word can end.
        let mut dag: Vec<Vec<usize>> = Vec::with_capacity(n);
        for k in 0..n {
            let mut ends = Vec::new();
            let mut i = k;
            let mut frag = chars[k].to_string();
            while i < n && self.words.starts(&frag) {
                if self.word_freq(&frag) > 0 {
                    ends.push(i);
                }
                i += 1;
                if i < n {
                    frag.push(chars[i]);
                }
            }
            if ends.is_empty() {
                ends.push(k);
            }
            dag.push(ends);
        }
        // The likeliest route (ties go to the longer word, as Python's max of tuples does).
        let mut route: Vec<(f64, usize)> = vec![(0.0, 0); n + 1];
        for idx in (0..n).rev() {
            let mut best: Option<(f64, usize)> = None;
            for &x in &dag[idx] {
                let f = self.word_freq(&s(idx, x + 1));
                let p = (if f == 0 { 1.0f64 } else { f as f64 }).ln() - self.log_total + route[x + 1].0;
                if best.is_none_or(|(bp, bx)| p > bp || (p == bp && x > bx)) {
                    best = Some((p, x));
                }
            }
            route[idx] = best.unwrap_or((0.0, idx));
        }
        let mut buf = String::new();
        let flush = |buf: &mut String, out: &mut Vec<String>| {
            if buf.is_empty() {
                return;
            }
            if buf.chars().count() == 1 {
                out.push(std::mem::take(buf));
            } else if self.word_freq(buf) == 0 {
                self.hmm(&std::mem::take(buf), out);
            } else {
                out.extend(buf.chars().map(|c| c.to_string()));
                buf.clear();
            }
        };
        let mut x = 0;
        while x < n {
            let y = route[x].1 + 1;
            if y - x == 1 {
                buf.push(chars[x]);
            } else {
                flush(&mut buf, out);
                out.push(s(x, y));
            }
            x = y;
        }
        flush(&mut buf, out);
    }

    /// jieba's finalseg.cut: words not in the list, by the hidden Markov model.
    fn hmm(&self, sentence: &str, out: &mut Vec<String>) {
        // Blocks of [一-鿕]+ go through the model; the rest (none here) as they are.
        let chars: Vec<char> = sentence.chars().collect();
        let n = chars.len();
        let em = |s: usize, c: char| *self.emit[s].get(&c).unwrap_or(&MIN_FLOAT);
        let mut v = vec![[0.0f64; 4]; n];
        let mut path: Vec<Vec<u8>> = STATES.iter().map(|&y| vec![y]).collect();
        for (s, &y) in STATES.iter().enumerate() {
            let _ = y;
            v[0][s] = self.start[s] + em(s, chars[0]);
        }
        for t in 1..n {
            let mut newpath: Vec<Vec<u8>> = vec![Vec::new(); 4];
            for (s, &y) in STATES.iter().enumerate() {
                let e = em(s, chars[t]);
                // max over (prob, previous state): ties go to the later letter, as in Python.
                let mut best: Option<(f64, usize)> = None;
                for p in prev(s) {
                    let prob = v[t - 1][p] + self.trans[p][s] + e;
                    if best.is_none_or(|(bp, bs)| prob > bp || (prob == bp && STATES[p] > STATES[bs])) {
                        best = Some((prob, p));
                    }
                }
                let (prob, from) = best.unwrap();
                v[t][s] = prob;
                let mut np = path[from].clone();
                np.push(y);
                newpath[s] = np;
            }
            path = newpath;
        }
        let (e, s) = (v[n - 1][2], v[n - 1][3]);
        let last = if e > s { 2 } else { 3 }; // ties: 'S' > 'E'
        let pos = &path[last];
        let (mut begin, mut nexti) = (0, 0);
        for (i, &c) in chars.iter().enumerate() {
            match pos[i] {
                b'B' => begin = i,
                b'E' => {
                    out.push(chars[begin..=i].iter().collect());
                    nexti = i + 1;
                }
                b'S' => {
                    out.push(c.to_string());
                    nexti = i + 1;
                }
                _ => {}
            }
        }
        if nexti < n {
            out.push(chars[nexti..].iter().collect());
        }
    }

    // ---------- pypinyin: syllables ----------

    /// pypinyin's longest-match cut of a word into its phrases (no_non_phrases=True).
    fn phrase_cut(&self, text: &str) -> Vec<String> {
        let mut out = Vec::new();
        let chars: Vec<char> = text.chars().collect();
        let mut at = 0;
        while at < chars.len() {
            let mut last_valid = 0; // length of the last whole phrase matched
            let mut all = true;
            let mut word = String::new();
            for (i, &c) in chars[at..].iter().enumerate() {
                word.push(c);
                if self.phrases.starts(&word) {
                    if self.phrases.find(&word).is_some() {
                        last_valid = i + 1;
                    }
                } else {
                    all = false;
                    break;
                }
            }
            if !all || last_valid > 0 {
                if last_valid > 0 {
                    out.push(chars[at..at + last_valid].iter().collect());
                    at += last_valid;
                } else {
                    out.push(chars[at].to_string());
                    at += 1;
                }
            } else {
                // The whole rest is a prefix of phrases but no phrase: one character at a time.
                let rest: String = chars[at..].iter().collect();
                if self.phrases.find(&rest).is_some() {
                    out.push(rest);
                } else {
                    out.extend(chars[at..].iter().map(|c| c.to_string()));
                }
                break;
            }
        }
        out
    }

    /// The syllables of one word (lazy_pinyin with tones), as indexes into the syllable table;
    /// `None` for a character with no reading.
    fn syllables_of(&self, word: &str) -> Vec<Option<u16>> {
        let mut out = Vec::new();
        for piece in self.phrase_cut(word) {
            match self.phrases.find(&piece) {
                Some(i) => out.extend(self.phrase_syllables[i].iter().map(|&s| Some(s))),
                None => out.extend(piece.chars().map(|c| self.chars.get(&c).copied())),
            }
        }
        out
    }

    // ---------- misaki: phonemes ----------

    /// The phonemes for `text`, as misaki's ZHG2P gives them: Chinese words (U+4E00–U+9FFF) with
    /// a space between, everything else as it is.
    pub fn phonemes(&self, text: &str) -> String {
        let is_zh = |c: char| ('\u{4E00}'..='\u{9FFF}').contains(&c);
        let mut out = String::new();
        let mut run = String::new();
        let mut zh_run = false;
        let finish = |run: &mut String, zh: bool, out: &mut String| {
            if run.is_empty() {
                return;
            }
            if zh {
                let words: Vec<String> = self
                    .words(run)
                    .iter()
                    .map(|w| {
                        self.syllables_of(w)
                            .into_iter()
                            .map(|s| s.and_then(|s| self.syllables.get(s as usize)).map_or("", String::as_str))
                            .collect::<String>()
                    })
                    .collect();
                out.push_str(&words.join(" "));
            } else {
                out.push_str(run);
            }
            run.clear();
        };
        for c in text.chars() {
            let z = is_zh(c);
            if z != zh_run {
                finish(&mut run, zh_run, &mut out);
                zh_run = z;
            }
            run.push(c);
        }
        finish(&mut run, zh_run, &mut out);
        out.replace('\u{32F}', "")
    }
}
