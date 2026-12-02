use sha2::{Digest, Sha256};

/// 256 distinct English words for 12-word (96-bit) zero-PII recovery phrases.
pub const WORDLIST: [&str; 256] = [
    "amber", "anchor", "anvil", "arch", "ash", "aspen", "atlas", "axle",
    "badge", "bale", "bark", "baron", "basin", "beacon", "beam", "bell",
    "bench", "birch", "blade", "blast", "blaze", "bleak", "bloom", "bolt",
    "bond", "bone", "boot", "bore", "bough", "box", "brace", "braid",
    "brake", "brass", "brawl", "bread", "brick", "bride", "ridge", "brine",
    "brook", "brow", "brush", "buck", "build", "bulb", "bulk", "bunk",
    "burn", "burr", "cable", "cage", "cairn", "calm", "camp", "canal",
    "cane", "cape", "card", "cargo", "cart", "case", "cast", "cave",
    "cedar", "cell", "chain", "chalk", "chant", "charm", "chart", "chase",
    "chasm", "cheap", "check", "chest", "chill", "chime", "chip", "choke",
    "chord", "cinder", "clamp", "clang", "clasp", "claw", "clay", "clean",
    "clear", "cleft", "clerk", "cliff", "climb", "cling", "cloak", "clock",
    "clod", "clog", "close", "cloth", "cloud", "clove", "club", "clunk",
    "coach", "coal", "coast", "coat", "cobble", "code", "coil", "coin",
    "cold", "collar", "comb", "cone", "copper", "cord", "core", "cork",
    "corn", "cost", "cot", "couch", "cough", "count", "court", "cove",
    "cover", "craft", "crag", "cramp", "crane", "crank", "crash", "crate",
    "crawl", "creek", "creep", "crest", "crew", "crib", "crime", "crisp",
    "crook", "crop", "cross", "crow", "crown", "crude", "cruel", "crumb",
    "crush", "crust", "crypt", "cube", "cuff", "cult", "curb", "cure",
    "curl", "curse", "curve", "cycle", "dale", "damp", "dance", "dare",
    "dark", "dart", "dash", "dawn", "day", "dead", "deal", "dean",
    "debt", "deck", "deed", "deep", "deer", "delve", "den", "dense",
    "dent", "depth", "desk", "dial", "dice", "dig", "dime", "dine",
    "ding", "dip", "dire", "dirt", "disc", "dish", "ditch", "dive",
    "dock", "dodge", "dome", "door", "dose", "dot", "doubt", "dough",
    "dove", "down", "draft", "drag", "drain", "drake", "drape", "draw",
    "dread", "dream", "drift", "drill", "drink", "drip", "drive", "drop",
    "drown", "drum", "dry", "duck", "duct", "dug", "duke", "dull",
    "dumb", "dump", "dune", "dusk", "dust", "duty", "dwarf", "dwell",
    "dye", "eager", "eagle", "ear", "early", "earn", "earth", "east",
    "easy", "echo", "edge", "eel", "egg", "eight", "elbow", "elder",
];

pub fn generate_phrase(entropy: [u8; 12]) -> Vec<&'static str> {
    entropy.iter().map(|&b| WORDLIST[b as usize]).collect()
}

pub fn phrase_to_string(words: &[&str]) -> String {
    words.join(" ")
}

pub fn normalize_and_validate_phrase(raw: &str) -> Result<String, String> {
    let parts: Vec<String> = raw
        .split_whitespace()
        .map(|w| w.trim().to_ascii_lowercase())
        .filter(|w| !w.is_empty())
        .collect();
    if parts.len() != 12 {
        return Err(format!(
            "Recovery phrase must be 12 words (got {})",
            parts.len()
        ));
    }
    for w in &parts {
        if !WORDLIST.contains(&w.as_str()) {
            return Err(format!("Unknown recovery word: {w}"));
        }
    }
    Ok(parts.join(" "))
}

fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    let digest = hasher.finalize();
    let mut out = String::with_capacity(digest.len() * 2);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Deterministic 32-char account ID derived locally from the normalized 12-word phrase.
pub fn derive_account_id(normalized_phrase: &str) -> String {
    let full = sha256_hex(&format!("tetra-account-v1:{normalized_phrase}"));
    full[..32].to_string()
}

/// Deterministic 64-char authentication key derived locally; the raw phrase never leaves the client.
pub fn derive_auth_key(normalized_phrase: &str) -> String {
    sha256_hex(&format!("tetra-authkey-v1:{normalized_phrase}"))
}

pub fn hash_verifier(salt_hex: &str, auth_key_hex: &str) -> String {
    sha256_hex(&format!("{salt_hex}:{auth_key_hex}"))
}

pub fn compute_challenge_proof(auth_key_hex: &str, nonce_hex: &str) -> String {
    sha256_hex(&format!("{auth_key_hex}:{nonce_hex}"))
}
