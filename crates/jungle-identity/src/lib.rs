//! The single identity constants module.
//!
//! `info()` metadata, the standalone menu, the release filename, `release/SHA256.txt` and the
//! README all derive from the constants here. Nothing else in the repository may hard-code them,
//! so the four places can never disagree.
pub mod sha256;

/// The AI model that wrote the game.
pub const MODEL: &str = "GLM-5.4";
/// The harness or agent that drove the model.
pub const CODE_AGENT: &str = "ClaudeCode";
/// The service the model ran through. `official` means the model maker's own service; an empty
/// string means no platform is declared. Stored exactly as agreed, even when it is `official`.
pub const MODEL_PLATFORM: &str = "official";
/// Public repository holding the game's source; `info()` reports it as `github-url`.
pub const GITHUB_URL: &str = "https://github.com/xmiao76/glm_jungle_web";
/// Release version of the game. The Cargo workspace version is its only source.
pub const GAME_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Version of the rules and search engine, which may stay fixed across art-only releases.
pub const ENGINE_VERSION: &str = "3.0.0";
/// Toolchain the release binary was built with, reported as `runtime`.
pub const RUNTIME: &str =
    "Rust 1.94.1 (wasm32-unknown-unknown) as a WebAssembly component via wit-bindgen";
/// Literal wire ID of the rules profile the binary implements.
pub const RULES_ID: &str = "desktop-jungle-v2";
/// SHA-256 of [`RULES_PROFILE`]. A build whose profile hashes differently must fail.
pub const RULES_DIGEST: &str = "a457bbc009e975a9eafe5ff1f8fa40ca2548f2a689b121c8c4ed99dd0f3fdc57";
/// The canonical rules profile, embedded byte for byte.
pub const RULES_PROFILE: &[u8] = include_bytes!("../../../rules/desktop-jungle-v2.json");
/// Longest `info()` field the Arena admits.
pub const METADATA_FIELD_MAX: usize = 160;

const OFFICIAL: &str = "official";
const GITHUB_PREFIX: &str = "https://github.com/";

/// True when the platform takes part in the title and the release filename.
fn is_declared(platform: &str) -> bool {
    !platform.is_empty() && platform != OFFICIAL
}

/// Lowercases `part` and collapses every run of characters outside `a-z0-9` into one hyphen,
/// with no hyphen left at either edge.
pub fn slug(part: &str) -> String {
    let mut out = String::with_capacity(part.len());
    let mut pending_hyphen = false;
    for character in part.chars() {
        if character.is_ascii_alphanumeric() {
            if std::mem::take(&mut pending_hyphen) {
                out.push('-');
            }
            out.push(character.to_ascii_lowercase());
        } else if !out.is_empty() {
            pending_hyphen = true;
        }
    }
    out
}

/// `<model> · <code-agent>`, plus ` · <model-platform>` when a platform is declared.
pub fn title_for(model: &str, code_agent: &str, platform: &str) -> String {
    let mut title = format!("{model} · {code_agent}");
    if is_declared(platform) {
        title.push_str(&format!(" · {platform}"));
    }
    title
}

/// `<model>-<code-agent>[-<model-platform>]-<version>.wasm`. The version keeps its dots.
pub fn release_filename_for(
    model: &str,
    code_agent: &str,
    platform: &str,
    version: &str,
) -> String {
    let mut name = format!("{}-{}", slug(model), slug(code_agent));
    if is_declared(platform) {
        name.push('-');
        name.push_str(&slug(platform));
    }
    format!("{name}-{version}.wasm")
}

/// The title the Arena catalog, seat pickers and leaderboard rank by.
pub fn title() -> String {
    title_for(MODEL, CODE_AGENT, MODEL_PLATFORM)
}

/// The filename of the Arena entrant this build produces.
pub fn release_filename() -> String {
    release_filename_for(MODEL, CODE_AGENT, MODEL_PLATFORM, GAME_VERSION)
}

/// SHA-256 of the embedded rules profile, recomputed rather than trusted.
pub fn rules_profile_digest() -> String {
    sha256::hex_digest(RULES_PROFILE)
}

/// The values `info()` reports, with field names in the brief's kebab-case spelling.
pub fn metadata_pairs() -> [(&'static str, String); 10] {
    [
        ("title", title()),
        ("game-version", GAME_VERSION.to_owned()),
        ("model", MODEL.to_owned()),
        ("code-agent", CODE_AGENT.to_owned()),
        ("model-platform", MODEL_PLATFORM.to_owned()),
        ("github-url", GITHUB_URL.to_owned()),
        ("engine-version", ENGINE_VERSION.to_owned()),
        ("runtime", RUNTIME.to_owned()),
        ("rules-id", RULES_ID.to_owned()),
        ("rules-digest", RULES_DIGEST.to_owned()),
    ]
}

/// A JSON object with the metadata and derived release names, for the Node build tooling.
pub fn json() -> String {
    let mut fields: Vec<(&str, String)> = metadata_pairs()
        .iter()
        .map(|(key, value)| (*key, value.clone()))
        .collect();
    for (key, value) in [
        ("release-filename", release_filename()),
        ("rules-profile-sha256", rules_profile_digest()),
    ] {
        fields.push((key, value));
    }
    let body: Vec<String> = fields
        .iter()
        .map(|(key, value)| format!("  {}: {}", quote(key), quote(value)))
        .collect();
    format!("{{\n{}\n}}\n", body.join(",\n"))
}

fn quote(value: &str) -> String {
    let mut out = String::from("\"");
    for character in value.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            control if control.is_control() => out.push_str(&format!("\\u{:04x}", control as u32)),
            plain => out.push(plain),
        }
    }
    out.push('"');
    out
}

/// Checks the identity against the Arena's admission rules. `Err` explains the first problem.
pub fn validate() -> Result<(), String> {
    if RULES_ID != "desktop-jungle-v2" {
        return Err(format!(
            "rules-id must be desktop-jungle-v2, found {RULES_ID}"
        ));
    }
    let profile_digest = rules_profile_digest();
    if profile_digest != RULES_DIGEST {
        return Err(format!(
            "rules profile hashes to {profile_digest}, expected {RULES_DIGEST}"
        ));
    }
    for (field, value) in metadata_pairs() {
        if value.chars().count() > METADATA_FIELD_MAX {
            return Err(format!(
                "{field} is longer than {METADATA_FIELD_MAX} characters"
            ));
        }
        let optional = matches!(field, "engine-version" | "model-platform");
        if value.is_empty() && !optional {
            return Err(format!("{field} must not be empty"));
        }
        if value.chars().any(char::is_control) {
            return Err(format!("{field} contains control characters"));
        }
    }
    if !GITHUB_URL.starts_with(GITHUB_PREFIX) || GITHUB_URL.len() == GITHUB_PREFIX.len() {
        return Err(format!("github-url must start with {GITHUB_PREFIX}"));
    }
    let filename = release_filename();
    let version = format!("-{GAME_VERSION}.wasm");
    if !filename.ends_with(&version) || filename.contains("--") || filename.starts_with('-') {
        return Err(format!("release filename is malformed: {filename}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMED: &str = "SomeProvider";

    #[test]
    fn slug_collapses_runs_trims_edges_and_lowercases() {
        assert_eq!(slug("Claude-Opus-5.5"), "claude-opus-5-5");
        assert_eq!(slug("ClaudeCode"), "claudecode");
        assert_eq!(slug("SomeProvider"), "someprovider");
        assert_eq!(slug("  GLM-5.4[1m] // build "), "glm-5-4-1m-build");
        assert_eq!(slug(""), "");
        assert_eq!(slug("--.."), "");
    }

    #[test]
    fn title_appends_only_a_declared_platform() {
        assert_eq!(
            title_for("Claude-Opus-5.5", "ClaudeCode", "official"),
            "Claude-Opus-5.5 · ClaudeCode"
        );
        assert_eq!(
            title_for("Claude-Opus-5.5", "ClaudeCode", ""),
            "Claude-Opus-5.5 · ClaudeCode"
        );
        assert_eq!(
            title_for("Claude-Opus-5.5", "ClaudeCode", NAMED),
            "Claude-Opus-5.5 · ClaudeCode · SomeProvider"
        );
    }

    #[test]
    fn release_filename_follows_the_briefs_examples() {
        assert_eq!(
            release_filename_for("Claude-Opus-5.5", "ClaudeCode", "official", "1.1.0"),
            "claude-opus-5-5-claudecode-1.1.0.wasm"
        );
        assert_eq!(
            release_filename_for("Claude-Opus-5.5", "ClaudeCode", NAMED, "1.1.0"),
            "claude-opus-5-5-claudecode-someprovider-1.1.0.wasm"
        );
        assert_eq!(
            release_filename_for("Claude-Opus-5.5", "ClaudeCode", "", "1.1.0"),
            "claude-opus-5-5-claudecode-1.1.0.wasm"
        );
    }

    #[test]
    fn the_title_never_contains_the_version() {
        assert!(!title().contains(GAME_VERSION));
        assert_eq!(title(), "GLM-5.4 · ClaudeCode");
        assert_eq!(release_filename(), "glm-5-4-claudecode-3.0.0.wasm");
    }

    #[test]
    fn the_embedded_rules_profile_hashes_to_the_rules_digest() {
        assert_eq!(rules_profile_digest(), RULES_DIGEST);
        assert_eq!(RULES_PROFILE.last(), Some(&b'\n'));
        assert!(
            !RULES_PROFILE.contains(&b'\r'),
            "the profile must keep LF line endings"
        );
    }

    #[test]
    fn the_identity_passes_the_admission_rules() {
        assert_eq!(validate(), Ok(()));
        assert!(GITHUB_URL.starts_with("https://github.com/"));
        let json = json();
        assert!(json.contains("\"release-filename\": \"glm-5-4-claudecode-3.0.0.wasm\""));
        assert!(json.contains("\"model-platform\": \"official\""));
    }
}
