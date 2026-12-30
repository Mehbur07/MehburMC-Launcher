//! Modrinth content install against a mock API: dependency resolution,
//! hash verification, "already present" detection and loader filtering.

use std::sync::Arc;

use launcher_core::content::install::{self, InstallRequest};
use launcher_core::content::missing;
use launcher_core::content::modrinth::ProjectType;
use launcher_core::events::NullSink;
use launcher_core::instance::{Instance, LoaderKind, LoaderSpec};
use launcher_core::net::{Allowlist, Http};
use launcher_core::{Ctx, Paths};
use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn sha1(b: &[u8]) -> String {
    use sha1::Digest;
    hex::encode(sha1::Sha1::digest(b))
}
fn sha512(b: &[u8]) -> String {
    use sha2::Digest;
    hex::encode(sha2::Sha512::digest(b))
}

fn version(uri: &str, id: &str, project: &str, file: &str, body: &[u8], deps: Value) -> Value {
    json!({
        "id": id, "project_id": project, "version_number": "1.0", "version_type": "release",
        "game_versions": ["1.20.1"], "loaders": ["fabric"],
        "files": [{"url": format!("{uri}/dl/{file}"), "filename": file, "primary": true,
                   "hashes": {"sha1": sha1(body), "sha512": sha512(body)}, "size": body.len()}],
        "dependencies": deps
    })
}

async fn json_route(server: &MockServer, p: &str, body: Value) {
    Mock::given(method("GET"))
        .and(path(p))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(server)
        .await;
}

fn fabric_instance() -> Instance {
    serde_json::from_value(json!({
        "name": "t", "mcVersion": "1.20.1",
        "loader": LoaderSpec { kind: LoaderKind::Fabric, version: None }
    }))
    .unwrap()
}

async fn setup() -> (MockServer, tempfile::TempDir, Ctx, std::path::PathBuf) {
    let server = MockServer::builder().start().await;
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::at(tmp.path().join("MehburMC"));
    paths.ensure_layout().unwrap();
    let mut ctx = Ctx::new(paths, Arc::new(NullSink), 4).unwrap();
    ctx.http = Http::new(Allowlist::with_loopback()).unwrap();
    ctx.endpoints.modrinth = server.uri();
    let game = tmp.path().join("game");
    std::fs::create_dir_all(game.join("mods")).unwrap();
    // Nothing installed yet: hash lookup finds nothing.
    Mock::given(method("POST"))
        .and(path("/v2/version_files"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
        .mount(&server)
        .await;
    (server, tmp, ctx, game)
}

#[tokio::test]
async fn installs_a_mod_with_its_required_dependency() {
    let (server, _tmp, ctx, game) = setup().await;
    let uri = server.uri();
    let (extra, api) = (b"sodium extra jar".as_slice(), b"fabric api jar".as_slice());

    // Root: newest compatible version of sodium-extra, filtered by loader + MC.
    Mock::given(method("GET"))
        .and(path("/v2/project/sodium-extra/version"))
        .and(query_param("loaders", r#"["fabric"]"#))
        .and(query_param("game_versions", r#"["1.20.1"]"#))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([version(
            &uri,
            "v-se",
            "SE",
            "sodium-extra-1.0.jar",
            extra,
            json!([{"project_id": "FA", "dependency_type": "required"},
                   {"project_id": "XX", "dependency_type": "optional"}])
        )])))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v2/project/FA/version"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([version(
            &uri,
            "v-fa",
            "FA",
            "fabric-api-0.92.jar",
            api,
            json!([])
        )])))
        .mount(&server)
        .await;
    json_route(
        &server,
        "/v2/project/SE",
        json!({"id": "SE", "slug": "sodium-extra", "title": "Sodium Extra"}),
    )
    .await;
    json_route(
        &server,
        "/v2/project/FA",
        json!({"id": "FA", "slug": "fabric-api", "title": "Fabric API"}),
    )
    .await;
    for (f, b) in [
        ("sodium-extra-1.0.jar", extra),
        ("fabric-api-0.92.jar", api),
    ] {
        Mock::given(method("GET"))
            .and(path(format!("/dl/{f}")))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(b.to_vec()))
            .expect(1)
            .mount(&server)
            .await;
    }

    let req = [InstallRequest {
        project: "sodium-extra".into(),
        project_type: ProjectType::Mod,
        version_id: None,
    }];
    let r = install::install(
        &ctx,
        &fabric_instance(),
        &game,
        &req,
        &install::quiet_progress(),
        &CancellationToken::new(),
    )
    .await
    .unwrap();
    let mut names = r.installed.clone();
    names.sort();
    assert_eq!(names, ["fabric-api-0.92.jar", "sodium-extra-1.0.jar"]);
    assert_eq!(
        std::fs::read(game.join("mods/fabric-api-0.92.jar")).unwrap(),
        api
    );
    assert_eq!(
        std::fs::read(game.join("mods/sodium-extra-1.0.jar")).unwrap(),
        extra
    );

    // Installing again: both projects are recognised by file name and skipped.
    let again = install::install(
        &ctx,
        &fabric_instance(),
        &game,
        &req,
        &install::quiet_progress(),
        &CancellationToken::new(),
    )
    .await
    .unwrap();
    assert!(again.installed.is_empty());
    assert_eq!(again.already_present, ["Sodium Extra"]);
}

#[tokio::test]
async fn reports_unavailable_and_rejects_vanilla_mods() {
    let (server, _tmp, ctx, game) = setup().await;
    Mock::given(method("GET"))
        .and(path("/v2/project/nothing/version"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .mount(&server)
        .await;
    let req = |p: &str| {
        [InstallRequest {
            project: p.into(),
            project_type: ProjectType::Mod,
            version_id: None,
        }]
    };
    let e = install::install(
        &ctx,
        &fabric_instance(),
        &game,
        &req("nothing"),
        &install::quiet_progress(),
        &CancellationToken::new(),
    )
    .await
    .unwrap_err();
    assert_eq!(e.code(), "loader.addonUnavailable");

    let mut vanilla = fabric_instance();
    vanilla.loader.kind = LoaderKind::Vanilla;
    let e = install::install(
        &ctx,
        &vanilla,
        &game,
        &req("sodium"),
        &install::quiet_progress(),
        &CancellationToken::new(),
    )
    .await
    .unwrap_err();
    assert_eq!(e.code(), "loader.addonUnavailable");
}

#[tokio::test]
async fn corrupted_downloads_are_rejected() {
    let (server, _tmp, ctx, game) = setup().await;
    let uri = server.uri();
    Mock::given(method("GET"))
        .and(path("/v2/project/bad/version"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([version(
            &uri,
            "v-bad",
            "BD",
            "bad.jar",
            b"expected",
            json!([])
        )])))
        .mount(&server)
        .await;
    json_route(
        &server,
        "/v2/project/BD",
        json!({"id": "BD", "slug": "bad", "title": "Bad"}),
    )
    .await;
    Mock::given(method("GET"))
        .and(path("/dl/bad.jar"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"tampered".to_vec()))
        .mount(&server)
        .await;
    let req = [InstallRequest {
        project: "bad".into(),
        project_type: ProjectType::Mod,
        version_id: None,
    }];
    let e = install::install(
        &ctx,
        &fabric_instance(),
        &game,
        &req,
        &install::quiet_progress(),
        &CancellationToken::new(),
    )
    .await
    .unwrap_err();
    assert_eq!(e.code(), "download.hashMismatch");
    assert!(
        !game.join("mods/bad.jar").exists(),
        "no unverified file is left behind"
    );
}

/// Performans modları (K111): biri bu sürüm için yoksa diğeri yine kurulur.
#[tokio::test]
async fn performance_mods_install_what_exists() {
    let (server, _tmp, ctx, game) = setup().await;
    let uri = server.uri();
    let jar = b"modernfix jar".as_slice();
    Mock::given(method("GET"))
        .and(path("/v2/project/modernfix/version"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([version(
            &uri,
            "v-mf",
            "MF",
            "modernfix-5.0.jar",
            jar,
            json!([])
        )])))
        .mount(&server)
        .await;
    json_route(
        &server,
        "/v2/project/MF",
        json!({"id": "MF", "slug": "modernfix", "title": "ModernFix"}),
    )
    .await;
    Mock::given(method("GET"))
        .and(path("/dl/modernfix-5.0.jar"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(jar.to_vec()))
        .mount(&server)
        .await;
    // FerriteCore bu sürüm için yok.
    json_route(&server, "/v2/project/ferrite-core/version", json!([])).await;

    let r = install::install_performance_mods(
        &ctx,
        &fabric_instance(),
        &game,
        &install::quiet_progress(),
        &CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(r.installed, ["modernfix-5.0.jar"]);
    assert_eq!(r.unavailable, ["FerriteCore"]);
    assert!(game.join("mods/modernfix-5.0.jar").is_file());
}

fn fabric_jar(id: &str) -> Vec<u8> {
    use std::io::Write;
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    z.start_file("fabric.mod.json", zip::write::SimpleFileOptions::default())
        .unwrap();
    write!(z, r#"{{"schemaVersion":1,"id":"{id}","version":"1"}}"#).unwrap();
    z.finish().unwrap().into_inner()
}

/// K115: aynı adı taşıyan yanlış proje kurulmaz, arama doğru modu bulur.
#[tokio::test]
async fn missing_mod_is_checked_by_its_own_id() {
    let (server, _tmp, ctx, game) = setup().await;
    let uri = server.uri();
    let (wrong, right) = (fabric_jar("something-else"), fabric_jar("coollib"));
    for (project, id, file, body) in [
        ("coollib", "BAD", "wrong.jar", &wrong),
        ("GOOD", "GOOD", "cool-library-1.jar", &right),
    ] {
        json_route(
            &server,
            &format!("/v2/project/{project}/version"),
            json!([version(&uri, &format!("v-{id}"), id, file, body, json!([]))]),
        )
        .await;
        Mock::given(method("GET"))
            .and(path(format!("/dl/{file}")))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(body.clone()))
            .mount(&server)
            .await;
    }
    json_route(
        &server,
        "/v2/version/v-GOOD",
        version(
            &uri,
            "v-GOOD",
            "GOOD",
            "cool-library-1.jar",
            &right,
            json!([]),
        ),
    )
    .await;
    json_route(
        &server,
        "/v2/project/GOOD",
        json!({"id": "GOOD", "slug": "cool-library", "title": "Cool Library"}),
    )
    .await;
    let hit = |id: &str| {
        json!({"project_id": id, "project_type": "mod", "slug": id, "title": id, "description": "",
               "author": "", "icon_url": null, "downloads": 1, "date_modified": "", "categories": []})
    };
    Mock::given(method("GET"))
        .and(path("/v2/search"))
        .and(query_param("query", "coollib"))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({"hits": [hit("BAD"), hit("GOOD")], "offset": 0, "limit": 20, "total_hits": 2}),
        ))
        .mount(&server)
        .await;
    json_route(&server, "/v2/project/BAD/version", json!([])).await;

    let (inst, progress, cancel) = (
        fabric_instance(),
        install::quiet_progress(),
        CancellationToken::new(),
    );
    let r = missing::install(&ctx, &inst, &game, "coollib", &progress, &cancel)
        .await
        .unwrap();
    assert_eq!(r.title, "Cool Library");
    assert_eq!(r.installed, ["cool-library-1.jar"]);
    let files: Vec<_> = std::fs::read_dir(game.join("mods")).unwrap().collect();
    assert_eq!(files.len(), 1, "the wrong mod never reaches the profile");

    for bad in ["../x", "a b", ""] {
        assert!(
            missing::install(&ctx, &inst, &game, bad, &progress, &cancel)
                .await
                .is_err()
        );
    }
}

/// Gerçek Modrinth ile: `cargo test -p launcher-core --test content_install
/// real_modrinth -- --ignored --nocapture`
#[tokio::test]
#[ignore = "needs the internet"]
async fn real_modrinth_finds_common_libraries() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::at(tmp.path().join("MehburMC"));
    paths.ensure_layout().unwrap();
    let ctx = Ctx::new(paths, Arc::new(NullSink), 4).unwrap();
    let inst = |kind| {
        let mut i = fabric_instance();
        i.loader.kind = kind;
        i
    };
    let mut failed = Vec::new();
    for (kind, id) in [
        (LoaderKind::Fabric, "fabric-api"),
        (LoaderKind::Fabric, "fabric-rendering-v1"),
        (LoaderKind::Fabric, "cloth-config"),
        (LoaderKind::Fabric, "yet_another_config_lib_v3"),
        (LoaderKind::Fabric, "fabric-language-kotlin"),
        (LoaderKind::Fabric, "architectury"),
        (LoaderKind::Forge, "geckolib"),
        (LoaderKind::Forge, "cloth_config"),
        (LoaderKind::Forge, "curios"),
        (LoaderKind::Forge, "kotlinforforge"),
        (LoaderKind::Forge, "bookshelf"),
    ] {
        let game = tmp.path().join(format!("{kind:?}-{id}"));
        std::fs::create_dir_all(game.join("mods")).unwrap();
        let (p, c) = (install::quiet_progress(), CancellationToken::new());
        match missing::install(&ctx, &inst(kind), &game, id, &p, &c).await {
            Ok(r) => println!("{kind:?} {id}: {} {:?}", r.title, r.installed),
            Err(e) => {
                println!("{kind:?} {id}: {}", e.detail());
                failed.push(id);
            }
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}
