//! Free Card Images acceptance through the CLI, the MCP process and the live reader.
//! Owner: Xingtong Chen

#[path = "support/gui_client.rs"]
mod gui_client;
#[path = "support/mcp_client.rs"]
mod mcp_client;

use assert_cmd::Command;
use gui_client::Gui;
use hmac::{Hmac, Mac};
use mcp_client::{Mcp, ScratchBox};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::Read;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::time::Duration;

// Complete 1 × 1 RGBA PNGs with distinct pixels and valid chunk CRCs.
const PNG: &[u8] = b"\x89\x50\x4e\x47\x0d\x0a\x1a\x0a\x00\x00\x00\x0d\x49\x48\x44\x52\x00\x00\
    \x00\x01\x00\x00\x00\x01\x08\x06\x00\x00\x00\x1f\x15\xc4\x89\x00\x00\x00\
    \x10\x49\x44\x41\x54\x78\x01\x01\x05\x00\xfa\xff\x00\x00\x00\x00\xff\x01\
    \x04\x01\x00\x79\x7e\x5e\x31\x00\x00\x00\x00\x49\x45\x4e\x44\xae\x42\x60\
    \x82";
const SECOND_PNG: &[u8] = b"\x89\x50\x4e\x47\x0d\x0a\x1a\x0a\x00\x00\x00\x0d\x49\x48\x44\x52\x00\x00\
    \x00\x01\x00\x00\x00\x01\x08\x06\x00\x00\x00\x1f\x15\xc4\x89\x00\x00\x00\
    \x10\x49\x44\x41\x54\x78\x01\x01\x05\x00\xfa\xff\x00\xff\x00\x00\xff\x05\
    \x00\x01\xff\xfa\x5c\x88\xd1\x00\x00\x00\x00\x49\x45\x4e\x44\xae\x42\x60\
    \x82";
const SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="2" height="3"><defs><clipPath id="clip1"><rect width="1" height="1"/></clipPath></defs><g clip-path="url(#clip1)"><rect width="2" height="3"/></g></svg>"#;
const SCRIPT_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>"#;

struct Archive(ScratchBox);

impl Archive {
    fn up() -> Self {
        Self(ScratchBox::up())
    }

    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.config_dir.join(name);
        fs::write(&path, bytes).unwrap_or_else(|err| panic!("write {}: {err}", path.display()));
        path
    }

    fn artifact(&self, sha: &str, extension: &str) -> PathBuf {
        self.archive_root.join("artifacts").join(format!("{sha}.{extension}"))
    }

    fn config(&self, key: &str, value: &str) {
        self.cmd().args(["config", "set", key, value]).assert().success();
    }

    fn gui(&self) -> Gui {
        let url = fs::read_to_string(self.archive_root.join("zt.gui")).expect("GUI URL record");
        let port = url.trim().strip_prefix("http://127.0.0.1:").expect("loopback GUI URL")
            .trim_end_matches('/').parse().expect("GUI port");
        let page = gui_client::page(port, "/");
        let token = page.split_once("name=\"zt-token\" content=\"")
            .and_then(|(_, rest)| rest.split_once('"')).expect("GUI token in reader page").0.to_owned();
        Gui { port, token }
    }

    fn add(&self, bytes: &[u8]) -> Value {
        cli_json(self.cmd().args(["artifact", "add", "-", "--json"]).write_stdin(bytes.to_vec()))
    }
}

impl Deref for Archive {
    type Target = ScratchBox;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Drop for Archive {
    fn drop(&mut self) {
        // ScratchBox also waits for daemon-owned files to close before removing the directory.
        let _ = self.cmd().arg("down").output();
    }
}

fn cli_json(command: &mut Command) -> Value {
    let assertion = command.assert().success();
    serde_json::from_slice(&assertion.get_output().stdout).expect("command returns JSON")
}

fn field<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap_or_else(|| panic!("expected {name} in {value}"))
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for chunk in bytes.chunks(3) {
        let a = chunk[0];
        let b = chunk.get(1).copied().unwrap_or_default();
        let c = chunk.get(2).copied().unwrap_or_default();
        text.push(ALPHABET[(a >> 2) as usize] as char);
        text.push(ALPHABET[(((a & 3) << 4) | (b >> 4)) as usize] as char);
        text.push(if chunk.len() > 1 { ALPHABET[(((b & 15) << 2) | (c >> 6)) as usize] as char } else { '=' });
        text.push(if chunk.len() > 2 { ALPHABET[(c & 63) as usize] as char } else { '=' });
    }
    text
}

fn figure(caption: &str, sha: &str) -> String {
    format!("![{caption}](artifact:{sha})")
}

fn pixel_bmp() -> [u8; 58] {
    let mut bmp = [0; 58];
    bmp[..2].copy_from_slice(b"BM");
    for (offset, byte) in [(2, 58), (10, 54), (14, 40), (18, 1), (22, 1), (26, 1), (28, 24), (34, 4)] {
        bmp[offset] = byte;
    }
    bmp
}

fn assert_image(value: &Value, bytes: &[u8], media: &str, dimensions: (u32, u32), duplicate: bool) {
    assert_eq!(value["sha256"], sha256(bytes), "{value}");
    assert_eq!(value["media_type"], media, "{value}");
    assert_eq!(value["width"], dimensions.0, "{value}");
    assert_eq!(value["height"], dimensions.1, "{value}");
    assert_eq!(value["deduplicated"], duplicate, "{value}");
}

fn topic(mcp: &mut Mcp, title: &str, body: &str) -> String {
    let card = mcp.ok("create_topic", json!({ "title": title, "body": body }));
    field(&card, "address").to_owned()
}

fn successor(mcp: &mut Mcp, args: Value) -> String {
    field(&mcp.ok("create_successor", args), "address").to_owned()
}

#[test]
fn cli_artifact_add_info_and_confirmed_prune_lifecycle() {
    let home = Archive::up();
    let png_path = home.file("estimates.png", PNG);
    let png = sha256(PNG);
    let caption = "Fig [1] & A";
    let markdown = figure("Fig &#91;1&#93; &amp; A", &png);
    home.cmd().args(["artifact", "add"]).arg(&png_path)
        .args(["--caption", caption]).assert().success().stdout(format!("{markdown}\n"));
    let added = cli_json(home.cmd().args(["artifact", "add"]).arg(&png_path)
        .args(["--caption", caption, "--json"]));
    assert_image(&added, PNG, "image/png", (1, 1), true);
    assert_eq!(added["markdown"], markdown);

    let added = home.add(SVG);
    let svg = field(&added, "sha256");
    assert_image(&added, SVG, "image/svg+xml", (2, 3), false);
    assert_eq!(added["markdown"], figure("", svg));

    let at = topic(&mut home.mcp(&[]), "Estimates", &format!("The figure shows the estimates.\n\n{markdown}"));
    let info = cli_json(home.cmd().args(["artifact", "info", &png, "--json"]));
    assert_eq!(info["status"], "present");
    assert_eq!(info["source"], json!({ "kind": "local" }));
    assert_eq!(info["cards"].as_array().unwrap().len(), 1);
    assert_eq!(info["cards"][0]["address"], at);
    assert_eq!(info["cards"][0]["occurrences"], 1);
    assert_eq!(info["total_occurrences"], 1);

    let corrupt = home.artifact(&"c".repeat(64), "png");
    fs::write(&corrupt, &PNG[..8]).unwrap();
    let png_blob = home.artifact(&png, "png");
    let png_sidecar = home.artifact(&png, "json");
    let svg_blob = home.artifact(svg, "svg");
    let svg_sidecar = home.artifact(svg, "json");
    let png_record = fs::read(&png_sidecar).unwrap();
    let svg_record = fs::read(&svg_sidecar).unwrap();
    let quarantine = home.config_dir.join("quarantine");
    let unchanged = || {
        assert_eq!(fs::read(&png_blob).unwrap(), PNG);
        assert_eq!(fs::read(&png_sidecar).unwrap(), png_record);
        assert_eq!(fs::read(&svg_blob).unwrap(), SVG);
        assert_eq!(fs::read(&svg_sidecar).unwrap(), svg_record);
        assert_eq!(fs::read(&corrupt).unwrap(), &PNG[..8]);
        assert!(!quarantine.exists());
    };

    let flags = ["artifact", "prune", "--older-than", "0s", "--json"];
    let dry = cli_json(home.cmd().args(flags));
    assert_eq!(dry["applied"], false);
    assert!(dry.get("confirm").is_none(), "{dry}");
    assert_eq!(dry["referenced"], json!({ "count": 1, "bytes": PNG.len() }));
    assert_eq!(dry["eligible"], json!({ "count": 1, "bytes": SVG.len() }));
    assert_eq!(dry["corrupt"], json!({ "count": 1, "bytes": 8 }));
    assert_eq!(dry["candidates"].as_array().unwrap().len(), 1);
    assert_eq!(dry["candidates"][0]["sha256"], svg);
    assert_eq!(dry["candidates"][0]["sidecar_present"], true);
    unchanged();

    let plan = cli_json(home.cmd().args(flags).arg("--apply"));
    assert_eq!(plan["applied"], false);
    let delete_token = field(&plan, "confirm");
    unchanged();
    home.cmd().args(flags).args(["--apply", "--confirm", "wrong-token"]).assert().failure();
    unchanged();

    // The quarantine destination is part of the confirmation plan.
    home.cmd().args(flags).args(["--apply", "--confirm", delete_token, "--move-to"])
        .arg(&quarantine).assert().failure();
    unchanged();
    let plan = cli_json(home.cmd().args(flags).args(["--apply", "--move-to"]).arg(&quarantine));
    assert_eq!(plan["applied"], false);
    let token = field(&plan, "confirm");
    assert_ne!(token, delete_token);
    unchanged();
    let moved = cli_json(home.cmd().args(flags).args(["--apply", "--confirm", token, "--move-to"])
        .arg(&quarantine));
    assert_eq!(moved["applied"], true);
    assert_eq!(moved["digests"], json!([svg]));
    assert_eq!(moved["pruned_count"], 1);
    assert!(!svg_blob.exists() && !svg_sidecar.exists());
    assert_eq!(fs::read(quarantine.join(svg_blob.file_name().unwrap())).unwrap(), SVG);
    assert_eq!(fs::read(quarantine.join(svg_sidecar.file_name().unwrap())).unwrap(), svg_record);
    assert_eq!(fs::read_dir(&quarantine).unwrap().count(), 2);
    assert_eq!(fs::read(png_blob).unwrap(), PNG);
    assert_eq!(fs::read(png_sidecar).unwrap(), png_record);
    assert_eq!(fs::read(corrupt).unwrap(), &PNG[..8]);
    assert_eq!(cli_json(home.cmd().args(flags))["corrupt"]["count"], 1);
}

fn card(gui: &Gui, at: &str) -> Value {
    gui.get(&format!("/api/card?at={}&text=1", at.replace('|', "%7C").replace('#', "%23")))
}

fn image_request(card: &Value, index: u32, sha: &str, action: &str) -> Value {
    json!({
        "card_id": field(card, "card_id"), "base_fingerprint": field(card, "authored_fingerprint"),
        "image": { "index": index, "sha256": sha }, "action": action,
    })
}

fn read_image_error((status, response): (u16, Value), code: u16, reason: &str) -> Value {
    assert_eq!(status, code, "{response}");
    assert_eq!(response["code"], reason, "{response}");
    response
}

fn upload(gui: &Gui, bytes: &[u8], with_token: bool) -> (u16, Value) {
    let url = format!("http://127.0.0.1:{}/api/artifact/upload", gui.port);
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(10)).build();
    let mut request = agent.post(&url).set("Content-Type", "application/octet-stream");
    if with_token {
        request = request.set("X-ZT-Token", &gui.token);
    }
    http_json(request.send_bytes(bytes))
}

fn http_json(result: Result<ureq::Response, ureq::Error>) -> (u16, Value) {
    let response = match result {
        Ok(response) | Err(ureq::Error::Status(_, response)) => response,
        Err(error) => panic!("GUI HTTP request failed: {error}"),
    };
    (response.status(), serde_json::from_reader(response.into_reader()).expect("GUI JSON response"))
}

#[test]
fn gui_http_upload_and_reader_card_image_mutations_with_mounts_and_locks() {
    let home = Archive::up();
    let gui = home.gui();
    let mut mcp = home.mcp(&[]);
    let (status, first) = upload(&gui, PNG, true);
    assert_eq!(status, 200, "{first}");
    assert_image(&first, PNG, "image/png", (1, 1), false);
    let (status, second) = upload(&gui, SECOND_PNG, true);
    assert_eq!(status, 200, "{second}");
    assert_image(&second, SECOND_PNG, "image/png", (1, 1), false);
    let sha1 = field(&first, "sha256");
    let sha2 = field(&second, "sha256");
    assert_eq!(first["markdown"], figure("", sha1));
    assert_eq!(second["markdown"], figure("", sha2));
    read_image_error(upload(&gui, PNG, false), 403, "invalid_gui_token");
    read_image_error(upload(&gui, b"ordinary text", true), 415, "unsupported_image");
    for invalid in [
        &PNG[..8], SCRIPT_SVG,
        b"<svg onload='alert(1)'/>", b"<svg><foreignObject/></svg>",
        b"<svg><use href='https://example.invalid/other.svg#x'/></svg>",
    ] {
        read_image_error(upload(&gui, invalid, true), 422, "invalid_image");
    }
    let (status, _) = upload(&gui, b"<html><body><svg/></body></html>", true);
    assert!(matches!(status, 415 | 422), "HTML wrapper returned {status}");

    // A streaming upload has no Content-Length for the server to check ahead of time.
    let oversized = ureq::AgentBuilder::new().timeout(Duration::from_secs(10)).build()
        .post(&format!("http://127.0.0.1:{}/api/artifact/upload", gui.port))
        .set("Content-Type", "application/octet-stream")
        .set("Transfer-Encoding", "chunked")
        .set("X-ZT-Token", &gui.token)
        .send(std::io::repeat(0).take(16 * 1024 * 1024 + 1));
    read_image_error(http_json(oversized), 413, "image_too_large");

    let response = ureq::AgentBuilder::new().timeout(Duration::from_secs(10)).build()
        .get(&format!("http://127.0.0.1:{}/artifact/{sha1}", gui.port)).call().unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(response.header("Cross-Origin-Resource-Policy"), Some("same-origin"));
    let mut bytes = Vec::new();
    response.into_reader().read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes, PNG);
    let meta = gui.get(&format!("/api/artifact?sha={sha1}"));
    assert_eq!(meta["held"], true);
    assert_eq!(meta["status"], "present");
    assert_eq!(meta["source"], json!({ "kind": "local" }));

    let link_target = topic(&mut mcp, "Methods", "A separate Card describes the method.");
    let book = mcp.ok("create_literature", json!({ "bibtex": "@book{Smith2024, title={Estimates}}" }));
    let root = field(&book, "address");
    let baseline = figure("Baseline estimates", sha1);
    let robustness = figure("Robustness comparison", sha1);
    let prose = format!("The robustness exercise uses the same table. See [[{link_target}]].");
    let after = "The comparison uses the same sample.";
    let body = format!("The original estimates are shown below.\n\n{baseline}\n\n{prose}\n\n{robustness}\n\n{after}");
    let at = successor(&mut mcp, json!({ "at": root, "title": "Comparison", "body": body }));
    let other = topic(&mut mcp, "Independent use", &baseline);
    let tree = mcp.ok("create_connection_tree", json!({ "title": "Estimates map" }));
    assert_eq!(tree["tree"], "~1");
    let mount = |mcp: &mut Mcp, parent: &Value, edge: &str| {
        mcp.ok("add_coordinate", json!({
            "tree": "~1", "parent_coord_id": parent, "edge": edge, "target_at": at,
        }))
    };
    let first_mount = mount(&mut mcp, &tree["root_placement_id"], "direct");
    let second_mount = mount(&mut mcp, &first_mount["coord_id"], "side");
    let bookmark = |mount: &Value| format!("place:{}", field(mount, "coord_id"));
    let first_view = bookmark(&first_mount);
    let second_view = bookmark(&second_mount);
    let opened = card(&gui, &second_view);
    assert_eq!(opened["address"], at);
    assert_eq!(opened["card_id"], card(&gui, &first_view)["card_id"]);
    let html = field(&opened, "html");
    for index in [0, 1] {
        assert!(html.contains(&format!("class=\"zt-figure block\" data-artifact=\"{sha1}\" data-image-index=\"{index}\"")), "{html}");
    }
    let links = mcp.ok("get_card", json!({ "at": at }))["outbound"].clone();
    let reverse = card(&gui, &link_target)["reverse_links"].clone();
    assert_eq!(reverse.as_array().unwrap().len(), 1);

    // A host-only Lock pins the mount but permits an edit at the unlocked Home.
    gui.lock("~1");
    let mut request = image_request(&opened, 1, sha1, "replace");
    request["coord_id"] = second_mount["coord_id"].clone();
    request["replacement_sha256"] = json!(sha2);
    let changed = gui.post("/api/card/image", &request);
    assert_eq!(changed["changed"], true);
    assert_ne!(changed["authored_fingerprint"], opened["authored_fingerprint"]);
    let replacement = figure("Robustness comparison", sha2);
    let expected = body.replace(&robustness, &replacement);
    for view in [&first_view, &second_view, &at] {
        let current = card(&gui, view);
        assert_eq!(field(&current, "body").trim_end(), expected);
        assert_eq!(current["authored_fingerprint"], changed["authored_fingerprint"]);
    }
    let map = mcp.ok("get_connection_tree", json!({ "tree": "~1" }));
    let mounted: Vec<_> = map["placements"].as_array().unwrap().iter()
        .filter(|station| station["home_address"] == at).collect();
    assert_eq!(mounted.len(), 2, "{map}");
    for station in mounted {
        assert_eq!(station["drift"]["differs"], true, "{station}");
    }
    assert_eq!(field(&card(&gui, &other), "body").trim_end(), baseline);
    let stale = read_image_error(gui.post_with("/api/card/image", &request), 409, "card_changed");
    assert_eq!(stale["current_fingerprint"], changed["authored_fingerprint"]);

    request["base_fingerprint"] = changed["authored_fingerprint"].clone();
    request["image"]["sha256"] = json!(sha2);
    request["action"] = json!("caption");
    request["caption"] = json!("[A] & [[1/0]]");
    let changed = gui.post("/api/card/image", &request);
    let current = card(&gui, &first_view);
    let encoded = figure("&#91;A&#93; &amp; &#91;&#91;1/0&#93;&#93;", sha2);
    assert_eq!(field(&current, "body").trim_end(), expected.replace(&replacement, &encoded));
    assert!(field(&current, "html").contains("[A] &amp; [[1/0]]"));
    assert_eq!(mcp.ok("get_card", json!({ "at": at }))["outbound"], links);
    assert_eq!(card(&gui, &link_target)["reverse_links"], reverse);

    request["action"] = json!("remove");
    request["base_fingerprint"] = changed["authored_fingerprint"].clone();
    gui.post("/api/card/image", &request);
    let removed = card(&gui, &second_view);
    let paragraphs: Vec<_> = field(&removed, "body").split("\n\n")
        .map(str::trim).filter(|paragraph| !paragraph.is_empty()).collect();
    assert_eq!(paragraphs, ["The original estimates are shown below.", baseline.as_str(), &prose, after]);
    assert!(!field(&removed, "html").contains("data-image-index=\"1\""));
    assert_eq!(fs::read(home.artifact(sha1, "png")).unwrap(), PNG);
    assert_eq!(fs::read(home.artifact(sha2, "png")).unwrap(), SECOND_PNG);
    assert_eq!(cli_json(home.cmd().args(["artifact", "info", sha2, "--json"]))["total_occurrences"], 0);

    gui.lock(root);
    let mut locked = image_request(&removed, 0, sha1, "remove");
    locked["coord_id"] = second_mount["coord_id"].clone();
    read_image_error(gui.post_with("/api/card/image", &locked), 409, "tree_locked");
    assert_eq!(card(&gui, &at)["authored_fingerprint"], removed["authored_fingerprint"]);
}

#[test]
fn mcp_artifact_roots_config_confines_and_disables_path_input() {
    let home = Archive::up();
    let allowed = home.config_dir.join("allowed");
    fs::create_dir(&allowed).unwrap();
    let inside = home.file("allowed/inside.png", PNG);
    let outside_dir = home.config_dir.join("allowed-sibling");
    fs::create_dir(&outside_dir).unwrap();
    let outside = home.file("allowed-sibling/outside.png", SECOND_PNG);
    let sha1 = sha256(PNG);
    let sha2 = sha256(SECOND_PNG);
    home.config("mcp_artifact_roots", allowed.to_str().unwrap());
    {
        let mut mcp = home.mcp(&[]);
        let stored = mcp.ok("store_artifact", json!({ "path": inside }));
        assert_eq!(stored["sha256"], sha1);
        assert_eq!(stored["deduplicated"], false);
        for path in [outside, allowed.join("..").join("allowed-sibling").join("outside.png")] {
            let error = mcp.refused("store_artifact", json!({ "path": path }));
            assert!(error.to_string().contains("outside the allowed MCP artifact roots"), "{error}");
        }
        assert!(!home.artifact(&sha2, "png").exists());
    }

    home.config("mcp_artifact_roots", "off");
    let mut mcp = home.mcp(&[]);
    let error = mcp.refused("store_artifact", json!({ "path": inside }));
    assert!(error.to_string().contains("path input is disabled"), "{error}");
    let stored = mcp.ok("store_artifact", json!({ "data_base64": base64(SECOND_PNG) }));
    assert_eq!(stored["sha256"], sha2);
    assert_eq!(stored["deduplicated"], false);
    assert_eq!(fs::read(home.artifact(&sha2, "png")).unwrap(), SECOND_PNG);
}

#[test]
fn dump_copies_verified_artifacts_and_sidecars_and_warns_without_failing() {
    let home = Archive::up();
    let mut mcp = home.mcp(&[]);
    let png = sha256(PNG);
    let corrupt = sha256(SECOND_PNG);
    let missing = sha256(SVG);
    let bmp_bytes = pixel_bmp();
    let bmp = sha256(&bmp_bytes);
    for bytes in [PNG, SECOND_PNG, SVG, &bmp_bytes] {
        assert_eq!(home.add(bytes)["sha256"], sha256(bytes));
    }
    let good_at = topic(&mut mcp, "Verified figures", &format!("{}\n\n{}", figure("PNG", &png), figure("BMP", &bmp)));
    let corrupt_at = topic(&mut mcp, "Tampered after filing", &figure("Damaged figure", &corrupt));
    let missing_at = topic(&mut mcp, "Removed after filing", &figure("Lost figure", &missing));
    fs::write(home.artifact(&corrupt, "png"), PNG).unwrap();
    fs::remove_file(home.artifact(&missing, "svg")).unwrap();
    fs::remove_file(home.artifact(&bmp, "json")).unwrap();
    let sidecar = fs::read(home.artifact(&png, "json")).unwrap();

    // An unreferenced blob is eligible for prune while the dump stages its live references.
    let unused = home.add(br#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"/>"#);
    let unused_sha = field(&unused, "sha256");
    let prune = ["artifact", "prune", "--apply", "--older-than", "0s", "--json"];
    let plan = cli_json(home.cmd().args(prune));
    assert_eq!(plan["applied"], false);
    assert_eq!(plan["candidates"].as_array().unwrap().len(), 1);
    assert_eq!(plan["candidates"][0]["sha256"], unused_sha);
    let token = field(&plan, "confirm");

    // ZIP is option 1 on Windows (bsdtar) and on Unix with the standard zip backend.
    let start = std::sync::Barrier::new(2);
    let output = std::thread::scope(|scope| {
        let dump = scope.spawn(|| {
            start.wait();
            let assertion = home.cmd().arg("dp").write_stdin("1\n").assert().success();
            assertion.get_output().clone()
        });
        start.wait();
        let applied = cli_json(home.cmd().args(prune).args(["--confirm", token]));
        assert_eq!(applied["digests"], json!([unused_sha]));
        dump.join().expect("dump worker")
    });
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("1. zip") && stdout.contains("dumped 3 cards to "), "{stdout}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    for warning in [
        format!("warning: skipping corrupt artifact {corrupt} referenced by {corrupt_at}"),
        format!("warning: skipping missing artifact {missing} referenced by {missing_at}"),
        format!("warning: missing sidecar for {bmp} referenced by {good_at}"),
    ] {
        assert!(stderr.lines().any(|line| line.trim() == warning), "missing {warning:?} in {stderr}");
    }
    let mut archives: Vec<_> = fs::read_dir(home.archive_root.join("dump")).unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "zip"))
        .collect();
    assert_eq!(archives.len(), 1, "{archives:?}");
    let archive = archives.pop().unwrap();
    let prefix = archive.file_stem().unwrap().to_str().unwrap();
    let mut zip = zip::ZipArchive::new(File::open(&archive).unwrap()).expect("read dump ZIP");
    let folder = format!("{prefix}/artifacts/");
    let mut entries: Vec<_> = zip.file_names().filter_map(|name| name.strip_prefix(&folder))
        .filter(|name| !name.is_empty()).map(str::to_owned).collect();
    entries.sort();
    let mut expected = [format!("{png}.png"), format!("{png}.json"), format!("{bmp}.bmp")];
    expected.sort();
    assert_eq!(entries, expected);
    for (name, bytes) in [
        (format!("{png}.png"), PNG),
        (format!("{png}.json"), sidecar.as_slice()),
        (format!("{bmp}.bmp"), bmp_bytes.as_slice()),
    ] {
        let mut entry = zip.by_name(&format!("{folder}{name}")).unwrap();
        let mut saved = Vec::new();
        entry.read_to_end(&mut saved).unwrap();
        assert_eq!(saved, bytes, "{name}");
    }
    assert!(!home.artifact(unused_sha, "svg").exists());
    assert!(!home.artifact(unused_sha, "json").exists());
}

fn scholar_provenance(home: &Archive, mcp: &mut Mcp, local: &Value) {
    const KEY: [u8; 32] = [0x11; 32];
    const PROTOCOL: &str = "ZET-SCHOLAR-BRIDGE-1";
    let server = tiny_http::Server::http("127.0.0.1:0").expect("start loopback Scholar fixture");
    let url = format!("http://{}", server.server_addr().to_ip().unwrap());
    home.file("scholar-bridge.json", &serde_json::to_vec(&json!({
        "client": "zet", "key_id": "fixture", "secret": "11".repeat(32), "url": url,
    })).unwrap());
    let signer = std::thread::spawn(move || {
        for name in ["first.png", "revised.png"] {
            for route in ["/bridge/v1/call", "/bridge/v1/artifact"] {
                let mut request = server.recv_timeout(Duration::from_secs(10)).unwrap()
                    .expect("Scholar bridge request");
                assert_eq!(request.url(), route);
                let nonce = request.headers().iter().find(|header| header.field.equiv("X-Zet-Bridge-Nonce"))
                    .unwrap().value.as_str().to_owned();
                let mut body = Vec::new();
                request.as_reader().read_to_end(&mut body).unwrap();
                let arguments: Value = serde_json::from_slice(&body).unwrap();
                let body = if route.ends_with("/call") {
                    assert_eq!(arguments["tool"], "list_work_artifacts");
                    assert_eq!(arguments["arguments"]["file_id"], 7);
                    serde_json::to_vec(&json!({ "result": { "work_id": 42,
                        "artifacts": [{ "path": name, "caption": "Scholar [Fig] & A" }] } })).unwrap()
                } else {
                    assert_eq!(arguments["path"], name);
                    assert_eq!(arguments["file_id"], 7);
                    PNG.to_vec()
                };
                let digest = sha256(&body);
                let mut mac = Hmac::<Sha256>::new_from_slice(&KEY).unwrap();
                mac.update(format!("{PROTOCOL} RESPONSE\n{nonce}\n200\n{digest}").as_bytes());
                let signature = format!("{:x}", mac.finalize().into_bytes());
                request.respond(tiny_http::Response::from_data(body)
                    .with_header(tiny_http::Header::from_bytes("X-Zet-Bridge-Signature", signature.as_bytes()).unwrap())
                    .with_header(tiny_http::Header::from_bytes("X-Zet-Bridge-File-Sha256", digest.as_bytes()).unwrap()))
                    .unwrap();
            }
        }
    });

    let sha = sha256(PNG);
    let sidecar = home.artifact(&sha, "json");
    let record = || serde_json::from_slice::<Value>(&fs::read(&sidecar).unwrap()).unwrap();
    assert_eq!(record()["source"], json!({ "kind": "local" }));
    let keep = |mcp: &mut Mcp, path: &str| {
        let stored = mcp.ok("scholar_archive_artifact", json!({ "file_id": 7, "path": path }));
        assert_eq!(stored["sha256"], sha);
        assert_eq!(stored["markdown"], figure("Scholar &#91;Fig&#93; &amp; A", &sha));
        assert_eq!(record()["source"]["path"], path);
        assert_eq!(record()["source"]["work_id"], 42);
    };
    keep(mcp, "first.png");
    let original = fs::read(&sidecar).unwrap();
    assert_eq!(mcp.ok("store_artifact", local.clone())["deduplicated"], true);
    assert_eq!(fs::read(&sidecar).unwrap(), original);
    keep(mcp, "revised.png");
    signer.join().expect("Scholar bridge fixture");

    let mut damaged = record();
    let source = damaged["source"].clone();
    damaged["file"] = json!("incorrect.png");
    fs::write(&sidecar, damaged.to_string()).unwrap();
    assert_eq!(mcp.ok("store_artifact", local.clone())["deduplicated"], true);
    assert_eq!(record(), json!({ "sha256": sha, "bytes": PNG.len(), "file": format!("{sha}.png"), "source": source }));
    fs::write(&sidecar, b"{broken").unwrap();
    assert_eq!(mcp.ok("store_artifact", local.clone())["deduplicated"], true);
    assert_eq!(record()["source"], json!({ "kind": "local" }));
}

fn exercise_card_image(gui: &Gui, at: &str, kind: &str, sha: &str, replacement: &str) {
    let opened = card(gui, at);
    assert_eq!(opened["type"], kind, "{at}: {opened}");
    let original = figure("Stored figure", sha);
    assert!(field(&opened, "body").contains(&original), "{at}: {opened}");
    let html = field(&opened, "html");
    assert!(html.contains("data-image-index=\"0\""), "{at}: {html}");
    let caption = "Edited $x | (H1) 图 2 标准误 3 & [A]";
    let encoded = "Edited $x | (H1) 图 2 标准误 3 &amp; &#91;A&#93;";
    let mut request = image_request(&opened, 0, sha, "caption");
    request["caption"] = json!(caption);
    let edited = gui.post("/api/card/image", &request);
    assert_eq!(edited["changed"], true, "{at}: {edited}");
    let current = card(gui, at);
    assert!(field(&current, "body").contains(&figure(encoded, sha)), "{at}: {current}");
    request = image_request(&current, 0, sha, "replace");
    request["replacement_sha256"] = json!(replacement);
    let edited = gui.post("/api/card/image", &request);
    assert_eq!(edited["changed"], true, "{at}: {edited}");
    let current = card(gui, at);
    assert!(field(&current, "body").contains(&figure(encoded, replacement)), "{at}: {current}");
    let edited = gui.post("/api/card/image", &image_request(&current, 0, replacement, "remove"));
    assert_eq!(edited["changed"], true, "{at}: {edited}");
    let current = card(gui, at);
    assert!(!field(&current, "body").contains("artifact:"), "{at}: {current}");
    for field in ["title", "type", "level", "facet", "form", "term", "bibtex"] {
        assert_eq!(current[field], opened[field], "{at}: image edits preserve {field}");
    }
}

#[test]
fn mcp_store_artifact_and_all_seven_card_types_with_images() {
    let home = Archive::up();
    let png_path = home.file("figure.png", PNG);
    let mut mcp = home.mcp(&[]);
    let path_input = json!({ "path": png_path, "caption": "Fig [1] & A" });
    let data_input = json!({ "data_base64": base64(SVG), "caption": "Clip [1] & A" });
    let png = sha256(PNG);
    let svg = sha256(SVG);
    for (args, bytes, media, caption) in [
        (&path_input, PNG, "image/png", "Fig &#91;1&#93; &amp; A"),
        (&data_input, SVG, "image/svg+xml", "Clip &#91;1&#93; &amp; A"),
    ] {
        for duplicate in [false, true] {
            let stored = mcp.ok("store_artifact", args.clone());
            let digest = sha256(bytes);
            assert_eq!(stored["sha256"], digest);
            assert_eq!(stored["media_type"], media);
            assert_eq!(stored["deduplicated"], duplicate);
            assert_eq!(stored["markdown"], figure(caption, &digest));
        }
    }
    for (args, reason) in [
        (json!({ "path": r"\\server\share\x.png" }), "UNC"),
        (json!({ "path": "foo.png:ads" }), "alternate data streams"),
        (json!({ "data_base64": base64(SCRIPT_SVG) }), "forbidden active element"),
        (json!({ "path": png_path, "data_base64": base64(SVG) }), "exactly one"),
    ] {
        let refused = mcp.refused("store_artifact", args);
        assert!(refused.to_string().contains(reason), "{refused}");
    }
    scholar_provenance(&home, &mut mcp, &path_input);

    let image = figure("Stored figure", &png);
    let topic_at = topic(&mut mcp, "Price adjustment", &format!("Trade slows when prices take time to adjust.\n\n{image}"));
    home.config("gate.stage", "enforce");
    home.config("gate.agent.I4", "off");
    let empty = mcp.refused("create_successor", json!({ "at": topic_at, "title": "Empty Idea", "body": "" }));
    assert_eq!(empty["error"], "card_check", "{empty}");
    assert!(empty.to_string().contains("I2"), "{empty}");
    let image_only = successor(&mut mcp, json!({ "at": topic_at, "title": "Adjustment diagram", "body": image }));
    let read = mcp.ok("get_card", json!({ "at": image_only }));
    assert_eq!(read["title"], "Adjustment diagram");
    assert_eq!(field(&read, "body").trim_end(), image);
    let refused = mcp.refused("edit_card", json!({ "at": image_only, "text": format!("# Title {}", figure("bad", &png)) }));
    let reason = refused.to_string();
    assert!(reason.contains("title") && reason.contains("image"), "{refused}");
    assert_eq!(mcp.ok("get_card", json!({ "at": image_only }))["title"], "Adjustment diagram");

    // The strict check above isolates the image-only rule. The structure matrix below uses
    // advisory stage so Cards can be built one part at a time.
    home.config("gate.stage", "advisory");
    let book = mcp.ok("create_literature", json!({
        "bibtex": "@book{ImageBook, title={Price adjustment}}", "body": image,
    }));
    let book_at = field(&book, "address");
    let anchor = successor(&mut mcp, json!({ "at": book_at, "title": "Price data", "body": format!("The first chapter explains the sample.\n\n{image}") }));
    let tree = mcp.ok("create_connection_tree", json!({ "title": "Adjustment map", "body": image }));
    let tree_at = field(&tree, "tree");
    let event_body = format!("**时间**：1980年\n**地点**：北京\n**参与者**：国务院\n**事件**：发布财政包干指令。\n\n{image}\n\n来源：[[{book_at}]] §1");
    let event = mcp.ok("create_connection_card", json!({
        "tree": tree_at, "parent_coord_id": tree["root_placement_id"], "type": "event",
        "title": "1980年的财政指令", "body": event_body,
    }));
    let event_at = field(&event, "handle");
    let finding_body = format!("**测量**：乡镇工业产值。\n**数据**：1984年县级统计。\n**方法**：县际比较。\n**结果**：\n- 产值上升约三成。\n\n{image}\n\n**局限**：样本只有十个县。\n**来源**：[[{book_at}]] 表 1");
    let finding = successor(&mut mcp, json!({
        "at": anchor, "kind": "side", "type": "finding", "title": "试点的工业产值",
        "body": finding_body,
    }));
    let estimates = successor(&mut mcp, json!({
        "at": image_only, "title": "产值的地区差异", "body": "县际比较采用相同的产值口径。",
    }));
    let hub_body = format!("## 样本\n- [[{image_only}]]：这张图说明价格调整。\n\n{image}\n\n## 产值\n- [[{estimates}]]：比较不同县的工业产值。");
    let hub = successor(&mut mcp, json!({
        "at": image_only, "kind": "side", "type": "hub", "level": "topic", "title": "价格研究的入口", "body": hub_body,
    }));
    let term_list = successor(&mut mcp, json!({
        "at": anchor, "kind": "side", "type": "term", "title": "术语表：价格",
        "body": format!("{image}\n\n## 术语表\n\n| 术语 | 不用 | 意思 | 首次定义 |\n| --- | --- | --- | --- |\n| 均衡 | 平衡 | 双方都不改变策略 | §1.1 |"),
    }));
    let term_head = successor(&mut mcp, json!({
        "at": term_list, "kind": "side", "type": "term", "term": "均衡", "title": "均衡",
        "body": format!("术语：均衡\n\n类别：概念\n\n## 释义\n\n双方都不改变策略。\n\n## 在本书中的作用\n\n第一章用它。\n\n来源：[[{book_at}]] §1.1\n\n{image}"),
    }));
    let term_part = successor(&mut mcp, json!({
        "at": term_head, "type": "term", "term": "均衡", "title": "均衡（续 2/2）：极限情形",
        "body": format!("双方可选择相同策略。\n\n{image}\n\n来源：[[{book_at}]] §1.2"),
    }));

    let cited_list = successor(&mut mcp, json!({
        "at": anchor, "kind": "side", "type": "cited", "title": "参考文献：价格研究",
        "body": format!("本卡是价格研究的参考文献表。\n\n{image}\n\n| 编号 | 文献 | 年份 | 引用处 | 关系 |\n| --- | --- | --- | --- | --- |\n| 1 | Lin. Price Adjustment. | 2020 | §1 | 依赖 |\n\n来源：[[{book_at}]] 参考文献"),
    }));
    let explanation = "本书用这篇文献说明价格迟滞。";
    let cited_body = format!("文献：Lin. Price Adjustment.\n引用处：§1（共 1 处）\n关系：依赖\n\n## 为什么引用\n\n{image}\n\n{explanation}\n\n## 在本书研究中的作用\n\n本书以此选择估计期。\n\n## 本书与该文献的关系\n\n本书依赖该文的价格度量。\n\n来源：[[{book_at}]] 参考文献第 1 条");
    let cited_work = successor(&mut mcp, json!({
        "at": cited_list, "kind": "side", "type": "cited", "title": "Lin（2020）：价格迟滞", "body": cited_body,
    }));

    let mut models = Vec::new();
    for (level, title, body) in [
        ("concept", "价格调整机制", format!("问题：为什么价格调整缓慢？\n\n**目标对象与标签**\n- 对象：price-adjustment\n\n**原语与判据**\n商家决定价格。\n\n**主要结果**\n价格逐步变化。\n\n**结构**\n- 设定\n\n{image}")),
        ("formal", "两期价格模型", format!("问题：商家何时更改价格？\n\n{image}\n\n**引入**\n调整需要付出成本。")),
        ("empirical", "价格调整回归", format!("问题：供给变化怎样影响价格？\n\n{image}\n\n比较处理组与对照组。")),
    ] {
        models.push(successor(&mut mcp, json!({
            "at": anchor, "kind": "side", "type": "model", "level": level, "title": title, "body": body,
        })));
    }
    let facet = successor(&mut mcp, json!({
        "at": models[0], "kind": "side", "facet": "设定", "title": "商家的价格选择",
        "body": format!("商家观察需求后选择价格。\n\n{image}"),
    }));
    let intuition = "调整成本使商家保留旧价格。";
    let formal_result_body = format!("调整成本提高时商家更少改价。\n\n**陈述**\n- 出处与力度：未编号（原文 §5）；力度：sufficient。\n- 条件与作用域：依赖 [[{}]]。\n\n**为什么**\n{intuition}\n\n{image}\n\n**依据**\n- 局部构造（行内）：见 §5 构造。\n\n来源：[[{book_at}]] §5", models[1]);
    let result = successor(&mut mcp, json!({
        "at": models[1], "kind": "side", "facet": "结果：价格迟滞", "title": "结果：价格迟滞", "body": formal_result_body,
    }));
    let estimate_lines = "- 表 1 第 2 列。\n- 值：0.70。\n- 标准误：0.21。";
    let estimate_body = format!("处理组的平均价格较高。\n\n**估计**\n- 估计量：[[{}]] 中的系数。\n{estimate_lines}\n\n{image}\n\n**量级**\n两个组相差约七成。\n\n**依据**\n依赖 [[{}]]。\n\n来源：[[{book_at}]] §5", models[2], models[2]);
    let estimate = successor(&mut mcp, json!({
        "at": models[2], "kind": "side", "facet": "估计：平均价格", "title": "估计：平均价格", "body": estimate_body,
    }));
    let math = successor(&mut mcp, json!({
        "at": anchor, "kind": "side", "type": "model", "form": "theorem", "title": "定理一：均衡存在",
        "body": format!("**陈述**\n(H1) 需求连续。\n\n{image}\n\n**思路**\n在价格区间内应用介值定理。"),
    }));

    let gui = home.gui();
    let bad_title = mcp.refused("create_literature", json!({
        "bibtex": format!("@book{{BadTitle, title={{Title {image}}}}}"),
    }));
    assert!(bad_title.to_string().contains("image"), "{bad_title}");
    let before = card(&gui, &cited_work);
    home.config("gate.stage", "enforce");
    let refused = mcp.refused("edit_card", json!({ "at": cited_work, "body": cited_body.replace(explanation, "") }));
    assert_eq!(refused["error"], "card_check", "{refused}");
    assert!(refused.to_string().contains("C1"), "{refused}");
    assert_eq!(card(&gui, &cited_work)["authored_fingerprint"], before["authored_fingerprint"]);
    let refused = mcp.refused("edit_card", json!({ "at": result, "body": formal_result_body.replace(intuition, "") }));
    assert_eq!(refused["error"], "card_check", "{refused}");
    assert!(refused.to_string().contains("FM3"), "{refused}");
    let two_results = finding_body.replace(&image, &format!("{image}\n\n- 投资支出也增加。"));
    let refused = mcp.refused("edit_card", json!({ "at": finding, "body": two_results }));
    assert_eq!(refused["error"], "card_check", "{refused}");
    assert!(refused.to_string().contains("F3"), "{refused}");
    let caption_only_source = event_body.replace("**地点**：北京\n", "")
        .replace(&image, &figure("地点：北京", &png));
    let refused = mcp.refused("edit_card", json!({ "at": event_at, "body": caption_only_source }));
    assert_eq!(refused["error"], "card_check", "{refused}");
    assert!(refused.to_string().contains("E2"), "{refused}");
    let caption_only_estimate = estimate_body.replace(estimate_lines, "")
        .replace(&image, &figure("图 2 标准误 3", &png));
    let refused = mcp.refused("edit_card", json!({ "at": estimate, "body": caption_only_estimate }));
    assert_eq!(refused["error"], "card_check", "{refused}");
    for rule in ["EM1", "EM2"] {
        assert!(refused.to_string().contains(rule), "{refused}");
    }
    home.config("gate.stage", "advisory");

    let unit = card(&gui, &math);
    let mut caption = image_request(&unit, 0, &png, "caption");
    caption["caption"] = json!("(H99) Label only in the figure");
    gui.post("/api/card/image", &caption);
    let model = mcp.ok("get_model", json!({ "at": math }));
    assert_eq!(model["math"]["labels"], json!(["H1"]), "{model}");
    mcp.ok("edit_card", json!({ "at": math, "body": unit["body"] }));

    let additional = successor(&mut mcp, json!({
        "at": estimates, "title": "样本限制", "body": "样本只包含十个县。",
    }));
    let draft = gui.post("/api/hub/draft", &json!({
        "cards": [additional], "question": "价格调整有何差异？",
        "reasons": { (additional.as_str()): "样本只覆盖十个县。" },
    }));
    assert_eq!(draft["destination"]["at"], hub);
    let (base, text) = (field(&draft["destination"], "base"), field(&draft["draft"], "text"));
    assert!(text.contains(&image), "the rewrite preserves the existing figure: {draft}");
    let check = |text: &str| gui.post("/api/hub/check", &json!({
        "at": hub, "how": "edit", "level": "topic", "text": text,
    }));
    let plain = check(&text.replace(&image, ""));
    let illustrated = check(text);
    assert_eq!(illustrated["ok"], plain["ok"], "{illustrated}");
    assert_eq!(illustrated["faults"], plain["faults"], "{illustrated}");
    gui.post("/api/edit", &json!({ "at": hub, "base": base, "text": text }));

    // Change the authored body via MCP, then drive caption/replace/remove through the reader.
    // Keep each type's own prose and structural metadata throughout the image edit.
    let cards = [
        (topic_at.as_str(), "idea"), (image_only.as_str(), "idea"), (book_at, "idea"),
        (tree_at, "idea"), (event_at, "event"), (&finding, "finding"), (&hub, "hub"),
        (&term_list, "term"), (&term_head, "term"), (&term_part, "term"),
        (&cited_list, "cited"), (&cited_work, "cited"), (&facet, "model"),
        (&result, "model"), (&estimate, "model"), (&math, "model"),
        (&models[0], "model"), (&models[1], "model"), (&models[2], "model"),
    ];
    for (at, kind) in cards {
        let opened = card(&gui, at);
        let edited = field(&opened, "body").replace(&image, &figure("Stored figure", &svg));
        assert_ne!(edited, field(&opened, "body"), "{at}");
        mcp.ok("edit_card", json!({ "at": at, "body": edited }));
        exercise_card_image(&gui, at, kind, &svg, &png);
    }
}

#[test]
fn reader_occurrence_indices_survive_charts_and_reference_images() {
    let home = Archive::up();
    let mut mcp = home.mcp(&[]);
    let gui = home.gui();
    let png = home.add(PNG);
    let second_png = home.add(SECOND_PNG);
    let first = field(&png, "sha256");
    let second = field(&second_png, "sha256");
    let definition = format!("[fig]: artifact:{first}");
    let hidden = figure("Hidden inside chart", first);
    let initial = format!("A leading figure follows!\n\n![First][fig]\n\n<div title=\"Chart!\">\n\n{hidden}\n\n</div>\n\nThe final figure is inline ![Last][fig].\n\n{definition}");
    let at = topic(&mut mcp, "Reference occurrences", &initial);
    let opened = card(&gui, &at);
    let html = field(&opened, "html");
    assert!(html.contains("data-image-index=\"0\""), "{html}");
    assert!(!html.contains("data-image-index=\"1\""), "{html}");
    assert!(html.contains(&format!("class=\"zt-figure inline\" data-artifact=\"{first}\" data-image-index=\"2\"")), "{html}");
    let mut change = image_request(&opened, 2, first, "replace");
    change["replacement_sha256"] = json!(second);
    gui.post("/api/card/image", &change);
    assert_eq!(field(&card(&gui, &at), "body").trim_end(), initial.replace("![Last][fig]", &figure("Last", second)));

    let legacy_at = topic(&mut mcp, "Legacy caption Link", &figure(&format!("Legacy [[{at}]]"), first));
    let legacy = card(&gui, &legacy_at);
    let inbound = card(&gui, &at)["reverse_links"].clone();
    assert_eq!(inbound.as_array().unwrap().len(), 1);
    let mut change = image_request(&legacy, 0, first, "caption");
    change["caption"] = json!("New caption");
    read_image_error(gui.post_with("/api/card/image", &change), 409, "legacy_links_in_image");
    change["action"] = json!("replace");
    change["replacement_sha256"] = json!(second);
    gui.post("/api/card/image", &change);
    assert_eq!(card(&gui, &at)["reverse_links"], inbound);
    gui.lock(&legacy_at);
    let reverse_addresses = |card: &Value| {
        card["reverse_links"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["address"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let locked = card(&gui, &legacy_at);
    let request = image_request(&locked, 0, second, "remove");
    read_image_error(gui.post_with("/api/card/image", &request), 409, "tree_locked");
    assert_eq!(reverse_addresses(&card(&gui, &at)), vec![legacy_at]);
}

#[test]
fn reply_insert_and_offline_export_keep_local_bmp_and_svg_figures() {
    let home = Archive::up();
    let gui = home.gui();
    let mut mcp = home.mcp(&[]);
    let bmp_bytes = pixel_bmp();
    let bmp = home.add(&bmp_bytes);
    let svg = home.add(SVG);
    let bmp_sha = field(&bmp, "sha256");
    let svg_sha = field(&svg, "sha256");
    let root = topic(&mut mcp, "Adjustment evidence", "The two figures explain adjustment.");
    let at = successor(&mut mcp, json!({
        "at": root, "title": "Evidence from prices", "body": "The sample covers two periods.",
    }));
    let target = card(&gui, &at);
    let reply_figure = figure("Stored figure", bmp_sha);
    let reply = gui.post("/api/reply", &json!({
        "at": at, "card_id": target["card_id"], "base": target["authored_fingerprint"],
        "text": format!("# Evidence from another sample\n\n印证 [[{at}]]：另一个样本也显示价格调整缓慢。\n\n{reply_figure}"),
    }));
    assert_eq!(reply["saved"], true, "{reply}");
    let reply_at = field(&reply, "address");
    let reply = card(&gui, reply_at);
    assert_eq!(reply["workspace"], "human", "{reply}");
    assert!(field(&reply, "body").contains(&reply_figure), "{reply}");

    let inserted_figures = format!("{}\n\n{}", figure("Pixel", bmp_sha), figure("Static clipping", svg_sha));
    let text = format!("# Related figures\n\nThe price comparison uses two periods.\n\n{inserted_figures}");
    let plan = gui.post("/api/insert", &json!({ "before": at, "text": text }));
    assert_eq!(plan["confirm"], "insert", "{plan}");
    let inserted = gui.post("/api/insert", &json!({ "before": at, "text": text, "confirm": "insert" }));
    assert_eq!(inserted["address"], at);
    assert!(field(&card(&gui, &at), "body").contains(&inserted_figures));

    let output = home.cmd().arg("export").arg(&root)
        .env("ZT_SCHOLAR_NO_START", "1")
        .env("ZT_SCHOLAR_ARCHIVE", home.config_dir.join("unavailable-scholar-archive"))
        .assert().success();
    let stdout = String::from_utf8_lossy(&output.get_output().stdout);
    let folder = stdout.lines().find_map(|line| line.split_once(" to ").map(|(_, path)| path))
        .and_then(|line| line.rsplit_once(" (").map(|(path, _)| Path::new(path)))
        .unwrap_or_else(|| panic!("export did not name its folder: {stdout}"));
    let data: Value = serde_json::from_reader(File::open(folder.join("cards.json")).unwrap()).unwrap();
    let exported = data["cards"].as_array().unwrap().iter().find(|card| card["address"] == at).unwrap();
    let html = field(exported, "html");
    assert_eq!(data["artifacts"].as_object().unwrap().len(), 2);
    assert!(!html.contains("/artifact/"), "{html}");
    for (digest, mime, bytes) in [(bmp_sha, "image/bmp", bmp_bytes.as_slice()), (svg_sha, "image/svg+xml", SVG)] {
        assert_eq!(data["artifacts"][digest]["type"], mime);
        assert_eq!(data["artifacts"][digest]["base64"], base64(bytes));
        assert!(html.contains(&format!("data-artifact=\"{digest}\"")), "{html}");
    }
    assert!(folder.join("index.html").is_file());
    exercise_card_image(&gui, reply_at, "idea", bmp_sha, svg_sha);
    let inserted = card(&gui, &at);
    let mut change = image_request(&inserted, 1, svg_sha, "caption");
    change["caption"] = json!("Revised clipping");
    let captioned = gui.post("/api/card/image", &change);
    change["base_fingerprint"] = captioned["authored_fingerprint"].clone();
    change["action"] = json!("replace");
    change["replacement_sha256"] = json!(bmp_sha);
    let replaced = gui.post("/api/card/image", &change);
    change["base_fingerprint"] = replaced["authored_fingerprint"].clone();
    change["action"] = json!("remove");
    change["image"]["sha256"] = json!(bmp_sha);
    gui.post("/api/card/image", &change);
    let current = card(&gui, &at);
    assert!(field(&current, "body").contains(&figure("Pixel", bmp_sha)), "{current}");
    assert!(!field(&current, "body").contains("Revised clipping"), "{current}");
}
