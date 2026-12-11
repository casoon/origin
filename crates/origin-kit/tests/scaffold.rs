//! What `origin new` produces, and the packaging rule the template has to keep.

use std::path::{Path, PathBuf};

/// Removes its directory again, whether the test passed or panicked.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("origin-kit-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("cannot create the scratch directory");
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The rule behind the `.in` suffix: `cargo package` skips every directory that holds
/// a `Cargo.toml`, so a template manifest under its real name would be missing from
/// the published crate — and `origin new` would write a project without a manifest.
/// A test, because the failure is invisible in a checkout and only appears after
/// `cargo install origin-kit` (ADR-0032).
#[test]
fn no_template_file_is_named_cargo_toml() {
    let offenders: Vec<&str> = origin_kit::template_files()
        .iter()
        .map(|(path, _)| *path)
        .filter(|path| {
            Path::new(path)
                .file_name()
                .is_some_and(|name| name == "Cargo.toml")
        })
        .collect();

    assert!(
        offenders.is_empty(),
        "these template manifests must be stored with the `.in` suffix, or `cargo \
         package` will drop their directories: {offenders:?}"
    );
}

#[test]
fn the_template_is_embedded() {
    let paths: Vec<&str> = origin_kit::template_files()
        .iter()
        .map(|(path, _)| *path)
        .collect();

    for expected in [
        "Cargo.toml.in",
        "app.toml",
        "src-tauri/Cargo.toml.in",
        "src-tauri/src/lib.rs",
        "src-tauri/icons/icon.icns",
        "xtask/Cargo.toml.in",
        "ui/src/App.svelte",
        // Dotfiles are the ones a packaging step drops without a word, and a project
        // without its CI workflow or `.gitignore` looks complete until the first push.
        ".github/workflows/ci.yml",
        ".github/workflows/release.yml",
        ".github/dependabot.yml",
        ".cargo/config.toml",
        ".gitignore",
    ] {
        assert!(paths.contains(&expected), "{expected} is not embedded");
    }
}

#[test]
fn a_scaffolded_project_has_no_placeholders_left() {
    let scratch = Scratch::new("scaffold");

    let options = origin_kit::Options {
        slug: "sample-app".to_owned(),
        name: "Sample App".to_owned(),
        id: "dev.example.sampleapp".to_owned(),
        into: scratch.0.clone(),
        local: None,
        license: None,
    };
    origin_kit::run(&options).expect("scaffolding failed");

    let project = scratch.0.join("sample-app");

    // The renamed manifests arrive under their real names, and nothing is left behind
    // under the suffix.
    for manifest in ["Cargo.toml", "src-tauri/Cargo.toml", "xtask/Cargo.toml"] {
        assert!(project.join(manifest).is_file(), "{manifest} is missing");
        assert!(
            !project.join(format!("{manifest}.in")).exists(),
            "{manifest}.in was written as well"
        );
    }

    // The icons survived the trip as bytes rather than as text.
    let icon = project.join("src-tauri").join("icons").join("icon.icns");
    assert!(
        std::fs::metadata(&icon).expect("no icon").len() > 0,
        "the icon is empty"
    );

    for file in text_files(&project) {
        let contents = std::fs::read_to_string(&file).expect("cannot read a generated file");
        assert!(
            leftover_placeholder(&contents).is_none(),
            "{} still contains the placeholder {}",
            file.display(),
            leftover_placeholder(&contents).unwrap_or_default()
        );
    }

    let manifest = std::fs::read_to_string(project.join("Cargo.toml")).expect("no Cargo.toml");
    assert!(manifest.contains("origin-app"));
    assert!(
        manifest.parse::<toml_edit::DocumentMut>().is_ok(),
        "the generated Cargo.toml is not valid TOML"
    );

    let app = std::fs::read_to_string(project.join("app.toml")).expect("no app.toml");
    assert!(app.contains("dev.example.sampleapp"));
    assert!(app.contains("\"Sample App\""));
}

/// Every file in the generated project that is checked for leftover placeholders.
///
/// Binary files are skipped by extension, and so is `pnpm-lock.yaml` and anything a
/// developer's tooling may have put there — nothing of that kind exists straight after
/// scaffolding, which is the state this test runs in.
fn text_files(directory: &Path) -> Vec<PathBuf> {
    let binary = ["png", "ico", "icns", "jpg", "jpeg", "webp"];
    let mut files = Vec::new();

    for entry in std::fs::read_dir(directory)
        .expect("cannot read the project")
        .flatten()
    {
        let path = entry.path();
        if path.is_dir() {
            files.extend(text_files(&path));
            continue;
        }
        let is_binary = path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| binary.contains(&extension));
        if !is_binary {
            files.push(path);
        }
    }

    files
}

/// The first `__SHOUTING__` token left in a file, if any.
///
/// Matched by shape rather than against the known list, so a placeholder added to the
/// template without a substitution fails this test instead of reaching a user's
/// project verbatim.
fn leftover_placeholder(contents: &str) -> Option<String> {
    let bytes = contents.as_bytes();
    let mut start = 0;

    while let Some(index) = contents[start..].find("__") {
        let open = start + index + 2;
        let length = contents[open..].find("__")?;
        let token = &bytes[open..open + length];
        let shouting = length >= 2
            && token
                .iter()
                .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || *byte == b'_');

        if shouting {
            return Some(format!("__{}__", &contents[open..open + length]));
        }

        start = open;
    }

    None
}

fn scaffold(name: &str, license: Option<&str>) -> (Scratch, PathBuf) {
    let scratch = Scratch::new(name);
    let options = origin_kit::Options {
        slug: "sample-app".to_owned(),
        name: "Sample App".to_owned(),
        id: "dev.example.sampleapp".to_owned(),
        into: scratch.0.clone(),
        local: None,
        license: license.map(str::to_owned),
    };
    origin_kit::run(&options).expect("scaffolding failed");
    let project = scratch.0.join("sample-app");
    (scratch, project)
}

fn read(project: &Path, file: &str) -> String {
    std::fs::read_to_string(project.join(file)).unwrap_or_else(|_| panic!("cannot read {file}"))
}

/// Without `--license` nothing of the licensing reaches the project: no file, no
/// dependency, no wiring, and no marker left over from the template's blocks.
#[test]
fn a_project_without_the_license_flag_has_no_licensing() {
    let (_scratch, project) = scaffold("without-license", None);

    assert!(!project.join("src-tauri/src/license.rs").exists());
    assert!(!project.join("ui/src/Settings.svelte").exists());

    for file in text_files(&project) {
        let contents = std::fs::read_to_string(&file).expect("cannot read a generated file");
        assert!(
            !contents.contains("origin-kit:")
                && !contents.contains("origin-license")
                && !contents.contains("LicenseService")
                && !contents.contains("LicensePanel")
                && !contents.contains("license_status"),
            "{} mentions licensing or a template marker",
            file.display()
        );
    }
}

#[test]
fn a_project_with_the_license_flag_is_licensable() {
    let (_scratch, project) = scaffold("with-license", Some("demo-tool"));

    let license = read(&project, "src-tauri/src/license.rs");
    assert!(license.contains("const TOOL: &str = \"demo-tool\";"));
    assert!(license.contains("PUBLIC_KEY"));
    assert!(project.join("ui/src/Settings.svelte").is_file());

    for manifest in ["Cargo.toml", "src-tauri/Cargo.toml"] {
        let contents = read(&project, manifest);
        assert!(contents.contains("origin-license"), "{manifest}");
        assert!(
            contents.parse::<toml_edit::DocumentMut>().is_ok(),
            "{manifest} is not valid TOML"
        );
    }

    let lib = read(&project, "src-tauri/src/lib.rs");
    assert!(lib.contains("commands::license_status"));
    assert!(lib.contains("LicenseModule"));
    assert_eq!(
        lib.matches(".invoke_handler(").count(),
        1,
        "both branches of the handler list were kept"
    );

    let commands = read(&project, "src-tauri/src/commands.rs");
    let client = read(&project, "ui/src/client.ts");
    for name in [
        "license_status",
        "license_set_key",
        "license_remove_key",
        "license_workstations",
        "license_release",
    ] {
        assert!(
            commands.contains(&format!("fn {name}(")),
            "{name} has no command"
        );
        assert!(
            client.contains(&format!("\"{name}\"")),
            "{name} has no client wrapper"
        );
    }

    assert!(read(&project, "app.toml").contains("license = true"));
    assert!(read(&project, "README.md").contains("`demo-tool`"));

    for file in text_files(&project) {
        let contents = std::fs::read_to_string(&file).expect("cannot read a generated file");
        assert!(
            !contents.contains("origin-kit:") && leftover_placeholder(&contents).is_none(),
            "{} keeps a marker or a placeholder",
            file.display()
        );
    }
}

#[test]
fn an_invalid_license_tool_id_is_refused_before_anything_is_written() {
    let scratch = Scratch::new("bad-license");
    let options = origin_kit::Options {
        slug: "sample-app".to_owned(),
        name: "Sample App".to_owned(),
        id: "dev.example.sampleapp".to_owned(),
        into: scratch.0.clone(),
        local: None,
        license: Some("Demo Tool".to_owned()),
    };

    let error = origin_kit::run(&options).expect_err("an invalid tool id was accepted");

    assert!(error.contains("license tool id"), "{error}");
    assert!(!scratch.0.join("sample-app").exists());
}
