//! The version `agent-cli --version` says. build.rs includes this file and
//! stamps its result into the binary as `AGENT_CLI_VERSION`.

/// The version to stamp: the release the release script names
/// (`AGENT_CLI_RELEASE`), as is; otherwise the development form
/// `1.2.3+<commits>.g<commit>[.dirty]`. `describe` is `git describe --tags
/// --long --dirty --always --match 'v[0-9]*'`: `v1.2.3-4-gabc1234[-dirty]`
/// from the nearest version tag, or without one only the short hash
/// (`abc1234[-dirty]`), then completed with `cargo_version` (Cargo.toml's) and
/// `commits` (`git rev-list --count HEAD`, all commits rather than those since
/// a tag). Only outside a repository, `cargo_version` alone.
pub fn stamp(
    release: Option<&str>,
    describe: Option<&str>,
    commits: Option<&str>,
    cargo_version: &str,
) -> String {
    if let Some(release) = release {
        return release.to_string();
    }
    let digits = |s: &str, radix| !s.is_empty() && s.chars().all(|c: char| c.is_digit(radix));
    let form = |version: &str, commits: &str, hash: &str, dirty: bool| {
        (digits(commits, 10) && digits(hash, 16)).then(|| {
            format!(
                "{version}+{commits}.g{hash}{}",
                if dirty { ".dirty" } else { "" }
            )
        })
    };
    describe
        .and_then(|describe| {
            let (rest, dirty) = describe
                .strip_suffix("-dirty")
                .map_or((describe, false), |rest| (rest, true));
            let mut parts = rest.rsplitn(3, '-');
            match (parts.next(), parts.next(), parts.next()) {
                (Some(hash), Some(since), Some(tag)) => form(
                    tag.strip_prefix('v')?,
                    since,
                    hash.strip_prefix('g')?,
                    dirty,
                ),
                (Some(hash), None, None) => form(cargo_version, commits?, hash, dirty),
                _ => None,
            }
        })
        .unwrap_or_else(|| cargo_version.to_string())
}

#[cfg(test)]
mod tests {
    use super::stamp;

    #[test]
    fn a_release_says_its_version_and_anything_else_says_where_it_was_built() {
        let tagged = Some("v1.2.3-4-gabc1234");
        assert_eq!(stamp(Some("1.2.4"), tagged, Some("9"), "0.1.0"), "1.2.4");
        assert_eq!(stamp(None, tagged, Some("9"), "0.1.0"), "1.2.3+4.gabc1234");
        let dirty = Some("v1.2.3-0-gabc1234-dirty");
        assert_eq!(stamp(None, dirty, None, "0.1.0"), "1.2.3+0.gabc1234.dirty");
        assert_eq!(stamp(None, None, None, "0.1.0"), "0.1.0");
        assert_eq!(stamp(None, Some("x-4-gabc1234"), None, "0.1.0"), "0.1.0");
        assert_eq!(stamp(None, Some("v1-4-abc1234"), None, "0.1.0"), "0.1.0");
    }

    #[test]
    fn a_clone_without_tags_stamps_the_development_form_from_cargo_version() {
        let untagged = |describe, commits| stamp(None, Some(describe), commits, "0.1.0");
        assert_eq!(untagged("abc1234", Some("42")), "0.1.0+42.gabc1234");
        assert_eq!(
            untagged("abc1234-dirty", Some("42")),
            "0.1.0+42.gabc1234.dirty"
        );
        assert_eq!(untagged("abc1234", None), "0.1.0");
        assert_eq!(untagged("abc1234", Some("x")), "0.1.0");
        assert_eq!(untagged("v1.0-dirty", Some("42")), "0.1.0");
        assert_eq!(
            stamp(Some("1.2.4"), Some("abc1234"), Some("42"), "0.1.0"),
            "1.2.4"
        );
    }
}
