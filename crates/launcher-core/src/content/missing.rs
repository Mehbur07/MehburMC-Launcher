//! Çökmede eksik olduğu görülen modu Modrinth'ten bulup kurar (K115).
//!
//! Elde yalnızca modun kendi kimliği (`cloth-config`) var; Modrinth'teki adı
//! başka olabilir ve aynı adı taşıyan ilgisiz bir proje de bulunabilir. Bu
//! yüzden aday önce kenara indirilir ve jar'ın içindeki kimlik tutmadan
//! profile hiçbir şey konmaz.

use std::path::Path;

use serde::Serialize;
use tokio_util::sync::CancellationToken;
use ts_rs::TS;

use super::install::{self, InstallRequest, download_item, modrinth_loaders, pick};
use super::metadata;
use super::modrinth::{self, ProjectType, SearchQuery, SearchSort, Version};
use crate::ctx::Ctx;
use crate::error::{CoreError, Result};
use crate::events::Progress;
use crate::instance::Instance;
use crate::net::download::Verify;

/// Kimliği Modrinth'teki kısa adından farklı, sık istenen modlar.
const ALIASES: &[(&str, &str)] = &[
    ("fabric", "fabric-api"),
    ("cloth-config2", "cloth-config"),
    ("cloth_config", "cloth-config"),
    ("architectury", "architectury-api"),
    ("kotlinforforge", "kotlin-for-forge"),
    ("yet_another_config_lib_v3", "yacl"),
    ("yet-another-config-lib", "yacl"),
    ("trinkets", "trinkets"),
    ("puzzleslib", "puzzles-lib"),
    ("resourcefullib", "resourceful-lib"),
];
/// Aramadan en çok bu kadar aday denenir.
const MAX_SEARCHED: usize = 4;
/// Kimliğine bakmak için bundan büyük dosya indirilmez.
const MAX_JAR: u64 = 100 * 1024 * 1024;

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MissingModResult {
    /// Kurulan modun Modrinth'teki adı.
    pub title: String,
    /// İndirilen dosyalar (gerekli bağımlılıklar dahil).
    pub installed: Vec<String>,
}

fn valid_id(id: &str) -> bool {
    (2..=64).contains(&id.len())
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Aranacak kısa adlar: bilinen ad, kimliğin kendisi, `_` yerine `-`.
fn slugs(id: &str) -> Vec<String> {
    let mut out = Vec::new();
    // `fabric-rendering-v1` gibi parçalar Fabric API'nin içindedir.
    let module = id.starts_with("fabric-")
        && id
            .rsplit_once("-v")
            .is_some_and(|(_, n)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
    if module {
        out.push("fabric-api".to_owned());
    }
    out.extend(
        ALIASES
            .iter()
            .filter(|(from, _)| *from == id)
            .map(|(_, to)| (*to).to_owned()),
    );
    out.push(id.to_owned());
    out.push(id.replace('_', "-"));
    let mut seen = std::collections::HashSet::new();
    out.retain(|s| seen.insert(s.clone()));
    out
}

pub async fn install(
    ctx: &Ctx,
    inst: &Instance,
    game_dir: &Path,
    mod_id: &str,
    progress: &Progress,
    cancel: &CancellationToken,
) -> Result<MissingModResult> {
    if !valid_id(mod_id) {
        return Err(CoreError::InvalidInstance(format!("mod id {mod_id:?}")));
    }
    let unavailable = || CoreError::AddonUnavailable {
        project: mod_id.to_owned(),
        loader: crate::loader::display_name(inst.loader.kind).into(),
        mc: inst.mc_version.clone(),
    };
    let loaders = modrinth_loaders(inst.loader.kind);
    if loaders.is_empty() {
        return Err(unavailable());
    }

    let mut tried: Vec<String> = Vec::new();
    for slug in slugs(mod_id) {
        if let Some(v) = check(
            ctx, inst, loaders, &slug, mod_id, &mut tried, progress, cancel,
        )
        .await?
        {
            return finish(ctx, inst, game_dir, v, progress, cancel).await;
        }
    }
    let hits = modrinth::search(
        ctx,
        &SearchQuery {
            query: mod_id.replace(['_', '-'], " "),
            project_type: ProjectType::Mod,
            game_version: Some(inst.mc_version.clone()),
            loader: loaders.first().map(|l| (*l).to_owned()),
            sort: SearchSort::Relevance,
            offset: 0,
        },
    )
    .await?
    .hits;
    for hit in hits.into_iter().take(MAX_SEARCHED) {
        let id = hit.project_id;
        if let Some(v) = check(
            ctx, inst, loaders, &id, mod_id, &mut tried, progress, cancel,
        )
        .await?
        {
            return finish(ctx, inst, game_dir, v, progress, cancel).await;
        }
    }
    Err(unavailable())
}

/// Projenin uygun sürümünü kenara indirir; jar gerçekten `mod_id` ise döner.
#[allow(clippy::too_many_arguments)]
async fn check(
    ctx: &Ctx,
    inst: &Instance,
    loaders: &[&str],
    project: &str,
    mod_id: &str,
    tried: &mut Vec<String>,
    progress: &Progress,
    cancel: &CancellationToken,
) -> Result<Option<Version>> {
    if cancel.is_cancelled() {
        return Err(CoreError::Cancelled);
    }
    let versions =
        modrinth::project_versions(ctx, project, loaders, Some(&inst.mc_version)).await?;
    let Some(version) = pick(versions) else {
        return Ok(None);
    };
    if tried.contains(&version.project_id) {
        return Ok(None);
    }
    tried.push(version.project_id.clone());
    let Some(file) = version
        .primary_file()
        .filter(|f| f.size.is_none_or(|s| s <= MAX_JAR))
    else {
        return Ok(None);
    };
    // Profil bu sırada ayrılmış olduğundan ad çakışmaz.
    let jar = ctx
        .paths
        .cache()
        .join(format!("missing-mod-{}.jar", inst.id));
    let downloaded = ctx
        .downloader()
        .run(
            vec![download_item(&jar, file)],
            Verify::Full,
            progress,
            cancel,
        )
        .await;
    let fits = downloaded.map(|_| metadata::brings_mod(&jar, mod_id));
    let _ = std::fs::remove_file(&jar);
    let fits = fits?;
    tracing::info!(%project, %mod_id, fits, "missing mod candidate");
    Ok(fits.then_some(version))
}

async fn finish(
    ctx: &Ctx,
    inst: &Instance,
    game_dir: &Path,
    version: Version,
    progress: &Progress,
    cancel: &CancellationToken,
) -> Result<MissingModResult> {
    let title = modrinth::project(ctx, &version.project_id).await?.title;
    let request = InstallRequest {
        project: version.project_id,
        project_type: ProjectType::Mod,
        version_id: Some(version.id),
    };
    let r = install::install(ctx, inst, game_dir, &[request], progress, cancel).await?;
    Ok(MissingModResult {
        title,
        installed: r.installed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_candidates() {
        assert_eq!(slugs("fabric-api"), ["fabric-api"]);
        assert_eq!(
            slugs("fabric-rendering-v1"),
            ["fabric-api", "fabric-rendering-v1"]
        );
        assert_eq!(slugs("cloth_config"), ["cloth-config", "cloth_config"]);
        assert_eq!(slugs("fabric-language-kotlin"), ["fabric-language-kotlin"]);
        assert!(valid_id("geckolib3") && !valid_id("../x") && !valid_id("a") && !valid_id("a b"));
    }
}
