//! Historical evidence is read only, and only by explicit request.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs, path::Path};

fn manifest() -> Value {
    let text = include_str!("fixtures/historical-step6-25/manifest.json").replace("\r\n", "\n");
    assert_eq!(format!("{:x}", Sha256::digest(text.as_bytes())),
        "4a9c32c4d1e4ab7e6cf51c9f3d4d3529810bbd4f0fc795046d9a16ab8c4fc33d");
    serde_json::from_str(&text).unwrap()
}

#[test]
fn historical_manifest_pins_both_revisions_and_the_two_changed_cards() {
    let fixture = manifest();
    let pairs = fixture["pairs"].as_array().unwrap();
    assert_eq!(pairs.len(), 25);
    let mut books = BTreeSet::new();
    let mut changes = Vec::new();
    for pair in pairs {
        let key = pair["citation_key"].as_str().unwrap();
        assert!(books.insert(key));
        let (a, b) = (&pair["scheduled"], &pair["final"]);
        assert!(a["revision"].as_u64().unwrap() <= b["revision"].as_u64().unwrap());
        for entry in [a, b] {
            let dir = entry["directory"].as_str().unwrap();
            assert!(dir.starts_with(&format!("{key}/finalize/audits/")) && !dir.contains(".."));
            assert_eq!(entry["files"].as_object().unwrap().len(), 4);
            for file in entry["files"].as_object().unwrap().values() {
                assert_eq!(file["sha256"].as_str().unwrap().len(), 64);
                assert!(file["bytes"].is_u64());
            }
        }
        let delta = pair["changed_cards"].as_array().unwrap();
        assert_eq!(a["files"]["audit-addresses.txt"], b["files"]["audit-addresses.txt"]);
        for name in ["audit-cards.json", "audit-faults.txt"] {
            assert_eq!(a["files"][name] == b["files"][name], delta.is_empty(), "{key}");
        }
        if !delta.is_empty() {
            assert_eq!(delta.len(), 1);
            assert_eq!(delta[0]["address"], key);
            assert_eq!(delta[0]["fields"], json!(["body"]));
            changes.push(key);
        }
    }
    assert_eq!(changes, ["johnson2000tunneling", "syverson2011what"]);
}

fn checked(path: &Path, expected: &Value) -> Vec<u8> {
    let bytes = fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(bytes.len(), expected["bytes"].as_u64().unwrap() as usize, "{}", path.display());
    assert_eq!(format!("{:x}", Sha256::digest(&bytes)), expected["sha256"], "{}", path.display());
    bytes
}

#[test]
fn verify_historical_files_when_requested() {
    let Some(root) = std::env::var_os("ZT_HISTORICAL_STEP6_ROOT") else { return };
    let root = Path::new(&root);
    assert!(root.is_absolute() && root.is_dir(), "requested historical root missing");
    let fixture = manifest();
    for pair in fixture["pairs"].as_array().unwrap() {
        let key = pair["citation_key"].as_str().unwrap();
        let base = root.join(key).join("finalize");
        let plan: Value = serde_json::from_slice(&checked(&base.join("audit-plan.json"), &pair["plan"])).unwrap();
        let last: Value = serde_json::from_slice(&checked(&base.join("final-report.json"), &pair["final_report"])).unwrap();
        assert_eq!(plan["run_id"], pair["run_id"]);
        let cards = |phase: &str, binding: &Value| {
            let entry = &pair[phase];
            let dir = root.join(entry["directory"].as_str().unwrap());
            let files = &entry["files"];
            assert_eq!(binding, &files["audit.json"]["sha256"]);
            let bytes = checked(&dir.join("audit.json"), &files["audit.json"]);
            let report: Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(report["archive_identity"]["id"], fixture["archive_id"]);
            assert_eq!(report["archive_revision"], entry["revision"]);
            assert_eq!(report["scope"], key);
            assert_eq!(report["complete"], true);
            assert_eq!(report["skip_models"], false);
            let mut rows = Vec::<Value>::new();
            for (k, name) in [("cards", "audit-cards.json"), ("faults", "audit-faults.txt"), ("addresses", "audit-addresses.txt")] {
                assert_eq!(report["sidecars"][format!("{k}_sha256")], files[name]["sha256"]);
                let bytes = checked(&dir.join(name), &files[name]);
                if k == "cards" { rows = serde_json::from_slice(&bytes).unwrap(); }
            }
            rows
        };
        let a = cards("scheduled", &plan["audit"]["report"]["sha256"]);
        let b = cards("final", &last["audit"]["final"]["audit_sha256"]);
        assert_eq!(a.len(), b.len());
        let mut diff = Vec::new();
        for (left, right) in a.iter().zip(b.iter()).filter(|(l,r)| l != r) {
            assert_eq!(left["card_id"], right["card_id"]);
            let fields: BTreeSet<_> = [left, right].into_iter().flat_map(|v| v.as_object().unwrap().keys())
                .filter(|k| left.get(*k) != right.get(*k)).collect();
            diff.push(json!({"card_id":left["card_id"],"address":left["address"],"fields":fields}));
        }
        assert_eq!(json!(diff), pair["changed_cards"], "{key}");
    }
}
