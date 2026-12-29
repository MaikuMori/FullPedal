//! Release notes as changie writes them: one Markdown file per version.

use anyhow::{Context, bail};

use crate::manifest::{Release, Section};

/// Reads one version's notes:
///
/// ```markdown
/// ## [v0.2.0] - 2026-12-20
///
/// ### Added
///
/// - An entry
/// ```
pub fn parse_release(text: &str) -> anyhow::Result<Release> {
    let mut lines = text.lines().map(str::trim_end).filter(|l| !l.is_empty());
    let heading = lines.next().context("empty release notes")?;
    let (version, date) = heading
        .strip_prefix("## [")
        .and_then(|rest| rest.split_once("] - "))
        .with_context(|| format!("expected `## [vX.Y.Z] - YYYY-MM-DD`, found `{heading}`"))?;
    let version = version.strip_prefix('v').unwrap_or(version);
    let mut release = Release {
        version: version
            .parse()
            .with_context(|| format!("reading version `{version}`"))?,
        date: date.trim().to_string(),
        sections: Vec::new(),
    };
    for line in lines {
        if let Some(kind) = line.strip_prefix("### ") {
            release.sections.push(Section {
                kind: kind.trim().to_string(),
                items: Vec::new(),
            });
            continue;
        }
        let Some(section) = release.sections.last_mut() else {
            bail!("`{line}` comes before any `### Kind` heading");
        };
        if let Some(item) = line.strip_prefix("- ") {
            section.items.push(item.trim().to_string());
        } else if let Some(last) = section.items.last_mut() {
            last.push(' ');
            last.push_str(line.trim());
        } else {
            bail!("`{line}` isn't a `- ` entry");
        }
    }
    Ok(release)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_changie_output() {
        let release = parse_release(
            "\n## [v0.2.0] - 2026-12-20\n\n### Added\n\n- Pedal `layers`\n- Second\n  wrapped\n\n\
             ### Fixed\n\n- A [link](https://example.com)\n",
        )
        .unwrap();
        assert_eq!(release.version.to_string(), "0.2.0");
        assert_eq!(release.date, "2026-12-20");
        assert_eq!(
            release.sections,
            vec![
                Section {
                    kind: "Added".into(),
                    items: vec!["Pedal `layers`".into(), "Second wrapped".into()],
                },
                Section {
                    kind: "Fixed".into(),
                    items: vec!["A [link](https://example.com)".into()],
                },
            ]
        );
    }

    #[test]
    fn rejects_stray_text() {
        assert!(parse_release("## [v0.2.0] - 2026-12-20\n\n- No heading\n").is_err());
        assert!(parse_release("# Changelog\n").is_err());
        assert!(parse_release("").is_err());
    }
}
