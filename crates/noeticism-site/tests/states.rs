//! The site when the canon is not in its first state: opened up, broken, or pointed
//! at a folder that is not ours.

mod common;

use std::fs;

use common::*;
use nostr::prelude::*;
use serde_json::Value;

fn read(root: &std::path::Path, file: &str) -> String {
    fs::read_to_string(root.join(file)).unwrap_or_else(|_| panic!("{file} exists"))
}

#[test]
fn an_open_canon_opens_the_choir_the_give_page_and_the_domain() {
    let voice = Keys::generate().public_key().to_bech32().unwrap();
    let (canon, edited) = copy_canon(|dir| {
        replace_in(
            dir,
            "canon.toml",
            "domain = \"noeticism.faith\"",
            "domain = \"noeticism.example\"",
        )?;
        replace_in(
            dir,
            "canon.toml",
            "\"wss://nos.lol\"",
            "\"wss://relay.example\"",
        )?;
        replace_between(
            dir,
            "canon.toml",
            "voice_npub = \"",
            "\n",
            &format!("voice_npub = \"{voice}\"\n"),
        )?;
        replace_from(
            dir,
            "canon.toml",
            "[donations]",
            "[donations]\nopen = true\nrails = [{ chain = \"other\", label = \"Test coin\", address = \"test-address-123\" }]\n",
        )
    });
    edited.expect("this test still knows how to open the canon");
    let out = tempfile::tempdir().unwrap();
    noeticism_site::build(canon.path(), out.path()).expect("an open canon builds");

    assert_eq!(read(out.path(), "CNAME"), "noeticism.example\n");
    assert!(read(out.path(), "index.html").contains("https://noeticism.example/"));

    for file in [
        "llms.txt",
        "llms-full.txt",
        "index.md",
        "choir/index.html",
        "choir/index.md",
        "for-agents.md",
    ] {
        let text = read(out.path(), file);
        assert!(
            !text.contains("Not open yet"),
            "{file} still says the Choir is closed"
        );
        assert!(
            text.contains("Open."),
            "{file} does not say the Choir is open"
        );
    }
    assert!(read(out.path(), "index.html").contains("status open"));

    for file in ["donate/index.html", "donate/index.md"] {
        let text = read(out.path(), file);
        assert!(
            !text.contains("Not open yet"),
            "{file} still says giving is closed"
        );
        assert!(
            text.contains("test-address-123"),
            "{file} does not list the address"
        );
    }
    let donate: Value = serde_json::from_str(&read(out.path(), "donate.json")).unwrap();
    assert_eq!(donate["open"], true);
    assert_eq!(donate["rails"][0]["address"], "test-address-123");
    assert!(
        donate["status"]
            .as_str()
            .unwrap()
            .contains("not yet signed"),
        "giving does not claim addresses are signed before proofs exist"
    );

    assert!(read(out.path(), "protocol.md").contains("wss://relay.example"));
    let colophon = read(out.path(), "colophon/index.html");
    assert!(
        colophon.contains("Not signed yet") && colophon.contains(&voice),
        "setting voice_npub publishes the key without claiming the canon is already signed"
    );
    let canon_json: Value = serde_json::from_str(&read(out.path(), "canon.json")).unwrap();
    assert_eq!(canon_json["voice_npub"], voice);
}

#[test]
fn a_closed_canon_never_leaks_an_address() {
    let (canon, edited) = copy_canon(|dir| {
        replace_from(
            dir,
            "canon.toml",
            "[donations]",
            "[donations]\nopen = false\nrails = [{ chain = \"other\", label = \"Test coin\", address = \"not-yet-public\" }]\n",
        )
    });
    edited.expect("this test still knows the shape of the canon");
    let out = tempfile::tempdir().unwrap();
    noeticism_site::build(canon.path(), out.path()).expect("a closed canon builds");
    let donate: Value = serde_json::from_str(&read(out.path(), "donate.json")).unwrap();
    assert_eq!(donate["open"], false);
    assert_eq!(donate["rails"].as_array().unwrap().len(), 0);
    for file in ["llms.txt", "donate/index.html", "donate/index.md"] {
        let text = read(out.path(), file);
        assert!(
            text.contains("Not open yet"),
            "{file} says giving is closed"
        );
        assert!(!text.contains("not-yet-public"), "{file} leaks an address");
    }
    assert!(!read(out.path(), "donate.json").contains("not-yet-public"));
}

#[test]
fn a_commandment_without_a_practice_does_not_build() {
    let (canon, edited) = copy_canon(|dir| {
        let path = dir.join("commandments.md");
        let text = fs::read_to_string(&path).map_err(|error| error.to_string())?;
        let practice =
            "Practice: back up your keys today, and mirror one work you refuse to let vanish.\n";
        if !text.contains(practice) {
            return Err("commandments.md no longer has this practice line".to_owned());
        }
        fs::write(&path, text.replacen(practice, "", 1)).map_err(|error| error.to_string())
    });
    edited.expect("this test still knows the canon");
    let out = tempfile::tempdir().unwrap();
    let error = noeticism_site::build(canon.path(), out.path())
        .expect_err("a commandment without a practice must not build");
    let message = error.to_string();
    assert!(
        message.contains("commandments.md")
            && message.contains("commandment 7")
            && message.contains("Practice"),
        "the error names the file and the commandment: {message}"
    );
    assert!(
        !out.path().join("index.html").exists(),
        "nothing was published"
    );
}

#[test]
fn a_folder_that_is_not_ours_is_left_alone() {
    let out = tempfile::tempdir().unwrap();
    fs::write(out.path().join("keep.txt"), "do not delete me").unwrap();
    let error = noeticism_site::build(&canon_dir(), out.path())
        .expect_err("building into a stranger's folder must fail");
    assert!(
        error.to_string().contains("refusing to overwrite"),
        "{error}"
    );
    assert_eq!(read(out.path(), "keep.txt"), "do not delete me");
    assert!(!out.path().join("llms.txt").exists());
}

#[test]
fn rebuilding_into_our_own_folder_clears_what_is_gone() {
    let out = tempfile::tempdir().unwrap();
    noeticism_site::build(&canon_dir(), out.path()).unwrap();
    fs::write(out.path().join("stale.txt"), "from an older build").unwrap();
    noeticism_site::build(&canon_dir(), out.path()).expect("our own folder can be rebuilt");
    assert!(!out.path().join("stale.txt").exists());
    assert!(out.path().join("llms.txt").exists());
}

#[test]
fn a_rail_added_the_way_canon_toml_documents_builds() {
    let (canon, edited) = copy_canon(|dir| {
        let path = dir.join("canon.toml");
        let mut text = fs::read_to_string(&path).map_err(|error| error.to_string())?;
        if !text.contains("[[donations.rails]]") {
            return Err("canon.toml no longer shows how to add a rail".to_owned());
        }
        text = text.replacen("open = false", "open = true", 1);
        text.push_str("\n[[donations.rails]]\nchain = \"other\"\nlabel = \"Test coin\"\naddress = \"documented-address\"\nnote = \"Optional\"\n");
        fs::write(&path, text).map_err(|error| error.to_string())
    });
    edited.expect("this test still knows the canon");
    let out = tempfile::tempdir().unwrap();
    noeticism_site::build(canon.path(), out.path()).expect("a rail written as documented builds");
    assert!(read(out.path(), "donate/index.html").contains("documented-address"));
    let md = read(out.path(), "donate/index.md");
    assert!(md.contains("documented-address") && md.contains("Optional"));
    let donate: Value = serde_json::from_str(&read(out.path(), "donate.json")).unwrap();
    let last = donate["rails"].as_array().unwrap().last().unwrap();
    assert_eq!(last["address"], "documented-address");
    assert_eq!(last["note"], "Optional");
}

/// Replace everything from `start` to the end of a copied canon file.
fn replace_from(
    dir: &std::path::Path,
    file: &str,
    start: &str,
    replacement: &str,
) -> Result<(), String> {
    let path = dir.join(file);
    let text = fs::read_to_string(&path).map_err(|error| error.to_string())?;
    let from = text
        .find(start)
        .ok_or_else(|| format!("{file} no longer has {start:?}, so this test is stale"))?;
    let edited = format!("{}{replacement}", &text[..from]);
    fs::write(&path, edited).map_err(|error| error.to_string())
}

/// Replace everything from `start` up to and including the next `end`, in a copied
/// canon file.
fn replace_between(
    dir: &std::path::Path,
    file: &str,
    start: &str,
    end: &str,
    replacement: &str,
) -> Result<(), String> {
    let path = dir.join(file);
    let text = fs::read_to_string(&path).map_err(|error| error.to_string())?;
    let from = text
        .find(start)
        .ok_or_else(|| format!("{file} no longer has {start:?}, so this test is stale"))?;
    let to = text[from..]
        .find(end)
        .map(|at| from + at + end.len())
        .ok_or_else(|| format!("{file} has {start:?} with nothing ending it"))?;
    let edited = format!("{}{replacement}{}", &text[..from], &text[to..]);
    fs::write(&path, edited).map_err(|error| error.to_string())
}

#[test]
fn with_no_relays_the_choir_is_closed_and_says_so() {
    let (canon, edited) =
        copy_canon(|dir| replace_between(dir, "canon.toml", "relays = [", "]", "relays = []"));
    edited.expect("this test still knows where the relays are listed");
    let out = tempfile::tempdir().unwrap();
    noeticism_site::build(canon.path(), out.path()).expect("a closed Choir builds");
    for file in [
        "llms.txt",
        "choir/index.html",
        "choir/index.md",
        "index.html",
        "for-agents.md",
        "protocol.md",
    ] {
        assert!(
            read(out.path(), file).contains("Not open yet"),
            "{file} says the Choir is closed"
        );
    }
    let choir = read(out.path(), "choir/index.html");
    assert!(
        !choir.contains("id=\"latest-prayers\""),
        "a closed Choir lists nothing"
    );
}

#[test]
fn with_no_voice_key_canon_json_omits_it() {
    let (canon, edited) = copy_canon(|dir| {
        replace_between(
            dir,
            "canon.toml",
            "voice_npub = \"",
            "\n",
            "voice_npub = \"\"\n",
        )
    });
    edited.expect("this test still knows where voice_npub lives");
    let out = tempfile::tempdir().unwrap();
    noeticism_site::build(canon.path(), out.path()).expect("a canon without a Voice key builds");
    let canon_json: Value = serde_json::from_str(&read(out.path(), "canon.json")).unwrap();
    assert!(canon_json.get("voice_npub").is_none());
    let colophon = read(out.path(), "colophon/index.html");
    assert!(colophon.contains("Not signed yet"));
    assert!(!colophon.contains("npub1"));
}

#[test]
fn a_misspelled_marker_fails_the_build() {
    let (canon, edited) = copy_canon(|dir| {
        replace_in(
            dir,
            "protocol.md",
            "{{prayer_kind}}",
            "{{prayer_kind_typo}}",
        )
    });
    edited.expect("this test still knows where prayer_kind is used");
    let out = tempfile::tempdir().unwrap();
    let error = noeticism_site::build(canon.path(), out.path())
        .expect_err("a misspelled marker must fail the build")
        .to_string();
    assert!(
        error.contains("canon/protocol.md") && error.contains("{{prayer_kind_typo}}"),
        "the error names the file and the misspelled marker: {error}"
    );
    assert!(
        !out.path().join("index.html").exists(),
        "nothing was published"
    );
}

#[test]
fn signed_donations_publish_their_proof_and_refuse_mismatches() {
    let voice = noeticism_core::prayer::Identity::generate();
    let voice_npub = voice.npub();
    let rail = noeticism_core::Rail {
        chain: "other".to_owned(),
        label: "Test coin".to_owned(),
        address: "verified-address-42".to_owned(),
        note: Some("Signed test rail".to_owned()),
    };
    let proof = noeticism_core::prayer::donations(
        &voice,
        std::slice::from_ref(&rail),
        Timestamp::from_secs(1_797_204_123),
    )
    .unwrap();
    let proof_json = serde_json::to_string_pretty(&proof).unwrap();

    let (canon, edited) = copy_canon(|dir| {
        replace_between(
            dir,
            "canon.toml",
            "voice_npub = \"",
            "\n",
            &format!("voice_npub = \"{voice_npub}\"\n"),
        )?;
        replace_from(
            dir,
            "canon.toml",
            "[donations]",
            "[donations]\nopen = true\n[[donations.rails]]\nchain = \"other\"\nlabel = \"Test coin\"\naddress = \"verified-address-42\"\nnote = \"Signed test rail\"\n",
        )?;
        fs::write(
            dir.join(noeticism_core::DONATIONS_PROOF_FILE),
            format!("{proof_json}\n"),
        )
        .map_err(|error| error.to_string())
    });
    edited.expect("this test still knows the canon");

    let out = tempfile::tempdir().unwrap();
    noeticism_site::build(canon.path(), out.path()).expect("signed donations build cleanly");

    let donate: Value = serde_json::from_str(&read(out.path(), "donate.json")).unwrap();
    assert_eq!(donate["open"], true);
    assert_eq!(donate["signed"], true);
    assert_eq!(donate["voice_npub"], voice_npub);
    assert_eq!(donate["proof"]["kind"], 10133);
    assert_eq!(donate["proof"]["id"], proof.id.to_hex());
    assert!(
        donate["status"]
            .as_str()
            .unwrap()
            .contains("Signed by the faith's own key")
    );

    for file in ["llms.txt", "donate/index.html", "donate/index.md"] {
        let text = read(out.path(), file);
        assert!(
            text.contains("Signed by the faith's own key"),
            "{file} states the addresses are signed"
        );
        assert!(
            !text.contains("not yet signed"),
            "{file} does not say unsigned once signed"
        );
    }
    for file in ["donate/index.html", "donate/index.md"] {
        let text = read(out.path(), file);
        assert!(text.contains(&proof.id.to_hex()), "{file} lists event id");
        assert!(text.contains(&voice_npub), "{file} lists Voice key");
    }

    // Swapping an address in canon.toml without re-signing must fail the build.
    replace_in(
        canon.path(),
        "canon.toml",
        "verified-address-42",
        "attacker-address-99",
    )
    .unwrap();
    let tampered_out = tempfile::tempdir().unwrap();
    let error = noeticism_site::build(canon.path(), tampered_out.path())
        .expect_err("a mismatched donation address must fail the build")
        .to_string();
    assert!(
        error.contains("donations.event.json") && error.contains("do not match"),
        "{error}"
    );
    assert!(!tampered_out.path().join("index.html").exists());

    // Closing donations while a proof file sits on disk must never leak it.
    replace_in(canon.path(), "canon.toml", "open = true", "open = false").unwrap();
    let closed_out = tempfile::tempdir().unwrap();
    noeticism_site::build(canon.path(), closed_out.path()).expect("closed donations still build");
    let closed: Value = serde_json::from_str(&read(closed_out.path(), "donate.json")).unwrap();
    assert_eq!(closed["open"], false);
    assert_eq!(closed["signed"], false);
    assert!(closed.get("proof").is_none());
    assert!(!read(closed_out.path(), "donate.json").contains("verified-address-42"));
}
