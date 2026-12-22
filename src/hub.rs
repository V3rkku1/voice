// Voice model search over Hugging Face: one listing of RVC repos (~2 MB), searched locally by file name,
// because most voices sit inside big collection repos that the Hub's own search (repo names only) can't see.
// Skipped: other sites (no public APIs), paging past the 1000 most downloaded repos per listing.
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub repo: String,
    pub file: String, // path inside the repo: .pth, .zip or .onnx
}

const LISTS: [&str; 2] = [
    "https://huggingface.co/api/models?search=rvc&limit=1000&full=true&sort=downloads",
    "https://huggingface.co/api/models?filter=rvc&limit=1000&full=true&sort=downloads",
];

/// Every voice file in the RVC repos on Hugging Face, most downloaded repos first.
pub fn fetch() -> Result<Vec<Hit>, String> {
    let mut all = vec![];
    for url in LISTS {
        let out = crate::system::hidden("curl").args(["-fsSL", "-A", "voice-changer", url]).output().map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err("couldn't reach Hugging Face".into());
        }
        all.extend(parse(&serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?));
    }
    let mut seen = HashSet::new();
    all.retain(|h| seen.insert((h.repo.clone(), h.file.clone())));
    Ok(all)
}

fn parse(v: &serde_json::Value) -> Vec<Hit> {
    let mut hits = vec![];
    for m in v.as_array().into_iter().flatten() {
        let repo = m["id"].as_str().unwrap_or_default();
        for s in m["siblings"].as_array().into_iter().flatten() {
            let file = s["rfilename"].as_str().unwrap_or_default();
            let (lower, base) = (file.to_lowercase(), file.rsplit('/').next().unwrap_or(file).to_lowercase());
            let voice = [".pth", ".zip", ".onnx"].iter().any(|e| lower.ends_with(e));
            // training checkpoints, optimizer state and the speech encoders are not voices
            let junk = ["g_", "d_", "f0g", "f0d", "rng_state", "optimizer", "hubert", "rmvpe", "vec-", "contentvec"].iter().any(|p| base.starts_with(p));
            if voice && !junk && !repo.is_empty() {
                hits.push(Hit { repo: repo.into(), file: file.into() });
            }
        }
    }
    hits
}

/// Hits whose repo or file name holds every word of the query, at most `max`.
pub fn search<'a>(hits: &'a [Hit], q: &str, max: usize) -> Vec<&'a Hit> {
    let words: Vec<String> = q.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return vec![];
    }
    hits.iter().filter(|h| {
        let text = format!("{}/{}", h.repo, h.file).to_lowercase().replace(['_', '-'], " ");
        words.iter().all(|w| text.contains(&w.replace(['_', '-'], " ")))
    }).take(max).collect()
}

impl Hit {
    pub fn url(&self) -> String {
        let enc = |s: &str| s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>();
        format!("https://huggingface.co/{}/resolve/main/{}", self.repo, self.file.split('/').map(enc).collect::<Vec<_>>().join("/"))
    }

    /// Name for the voice in the app: the file name, or the repo's when the file is just "model".
    pub fn name(&self) -> String {
        let stem = self.file.rsplit('/').next().unwrap_or(&self.file);
        let stem = stem.rsplit_once('.').map_or(stem, |s| s.0).replace(" - Weights.gg Model", "");
        let generic = ["model", "weights", "voice"].contains(&stem.to_lowercase().as_str());
        let name = if generic { self.repo.rsplit('/').next().unwrap_or(&self.repo).to_string() } else { stem };
        let name: String = name.chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
        name.trim_matches(['_', ' ', '.']).to_string()
    }

    pub fn ext(&self) -> String {
        self.file.rsplit_once('.').map(|e| e.1.to_lowercase()).unwrap_or_default()
    }
}

#[test]
fn finds_voices_by_file_name() {
    let v = serde_json::json!([
        {"id": "someone/valorant_rvc", "siblings": [{"rfilename": "README.md"}, {"rfilename": "brimstone/brimstone.pth"}, {"rfilename": "brimstone/brimstone.index"}, {"rfilename": "G_2333.pth"}]},
        {"id": "binant/SpongeBob_SquarePants__RVC_v2_", "siblings": [{"rfilename": "model.pth"}, {"rfilename": "hubert_base.pt"}]},
        {"id": "x/coll", "siblings": [{"rfilename": "Super Mario - Weights.gg Model.zip"}, {"rfilename": "a b/w?.onnx"}]}
    ]);
    let hits = parse(&v);
    assert_eq!(hits.len(), 4, "{hits:?}");
    assert_eq!(search(&hits, "brimstone", 10)[0].file, "brimstone/brimstone.pth");
    assert_eq!(search(&hits, "sponge bob", 10)[0].name(), "SpongeBob_SquarePants__RVC_v2");
    assert_eq!(search(&hits, "super mario", 10)[0].name(), "Super Mario");
    assert!(search(&hits, "nothing here", 10).is_empty() && search(&hits, "  ", 10).is_empty());
    assert_eq!(hits[3].url(), "https://huggingface.co/x/coll/resolve/main/a%20b/w%3F.onnx");
    assert_eq!(hits[3].name(), "w");
}

/// Live: HUB_Q=<words> cargo test --release -- --ignored hub_live --nocapture
#[test]
#[ignore]
fn hub_live() {
    let hits = fetch().unwrap();
    let q = std::env::var("HUB_Q").unwrap_or("spongebob".into());
    println!("{} voice files", hits.len());
    for h in search(&hits, &q, 5) {
        println!("{} <- {}", h.name(), h.url());
    }
}
