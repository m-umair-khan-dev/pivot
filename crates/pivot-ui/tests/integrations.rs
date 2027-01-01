// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The file managers' "Convert with Pivot" entries offer it for the same
//! types, and run the same command (PV2-T16).

use std::collections::BTreeSet;
use std::path::Path;

fn data(file: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/integrations")
        .join(file);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn value(text: &str, key: &str) -> String {
    text.lines()
        .find_map(|l| l.strip_prefix(&format!("{key}=")))
        .unwrap_or_else(|| panic!("no {key}="))
        .to_owned()
}

fn types(text: &str, key: &str) -> BTreeSet<String> {
    value(text, key)
        .split(';')
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .collect()
}

#[test]
fn every_file_manager_entry_offers_the_same_types_and_command() {
    let nemo = data("nemo/pivot.nemo_action");
    let actions = data("file-manager-actions/pivot.desktop");
    assert_eq!(types(&actions, "MimeTypes"), types(&nemo, "Mimetypes"));
    assert!(types(&nemo, "Mimetypes").len() > 40);
    for text in [&nemo, &actions, &data("dolphin/pivot.desktop")] {
        assert_eq!(value(text, "Exec"), "pivot-app %U");
    }
    assert_eq!(value(&actions, "Type"), "Action");
    assert_eq!(value(&actions, "Profiles"), "files;");
    assert!(actions.contains("[X-Action-Profile files]"));
    assert_eq!(value(&actions, "SelectionCount"), ">0");
}
