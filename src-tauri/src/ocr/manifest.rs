//! OCR 资产清单：远端拉取优先，编译期内置兜底（完全离线也能装）。
//!
//! v2 把资产分成三层：`runtime`（onnxruntime，按平台）、`shared`（det + cls，
//! 语言无关）与 `packs`（每种/每组语言一个 rec 模型）。下载器只拉“运行时 +
//! 共享模型 + 用户勾选的语言包”，语言包可以单独增删。
//!
//! `schema_version: 1` 的旧清单仍可解析：把 `bundles` 归一化成 packs，把 runtime /
//! det / cls 从 `files.kind` 推出来，保证已安装 1.0.0 资产的用户升级后仍能用。
//! 清单本身不含机密；每个文件带 `size` 与 `sha256`，下载器逐文件校验。

use std::collections::{BTreeSet, HashMap};
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// 清单地址（按顺序尝试）。远端未发布时直接落到内置清单。
pub const MANIFEST_URLS: [&str; 3] = [
    "https://modelscope.cn/models/KrisShin/Bead-OCR/resolve/master/ocr-manifest.json",
    "https://gitee.com/KrisShin/Bead/raw/dev/scripts/ocr/ocr-manifest.json",
    "https://raw.githubusercontent.com/KrisShin/Bead/dev/scripts/ocr/ocr-manifest.json",
];

/// 内置兜底：直接复用仓库里的清单，发布资产时两边天然一致。
const BUILTIN_MANIFEST: &str = include_str!("../../../scripts/ocr/ocr-manifest.json");

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Manifest {
    pub schema_version: u32,
    pub version: String,
    #[serde(default)]
    pub tag: String,
    /// 运行时层：旧 v2 是单个对象（只有 Windows dll）；新 v2 是平台数组。
    #[serde(default)]
    pub runtime: RuntimeSpec,
    /// 语言无关的共享模型：det + cls。
    #[serde(default)]
    pub shared: Layer,
    /// 语言包：每个包一份 rec 模型（v5 模型已内嵌字符字典）。
    #[serde(default)]
    pub packs: Vec<Pack>,
    /// v1 兼容字段；v2 清单不写。
    #[serde(default)]
    pub bundles: Vec<Bundle>,
    pub files: Vec<Asset>,
}

/// 运行时资产：可以是旧版单层对象，或按平台拆分的数组。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RuntimeSpec {
    Single(Layer),
    Platforms(Vec<RuntimeAsset>),
}

impl Default for RuntimeSpec {
    fn default() -> Self {
        Self::Single(Layer::default())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RuntimeAsset {
    pub platform: String,
    #[serde(default)]
    pub arch: String,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub total_size: u64,
}

impl RuntimeAsset {
    fn matches(&self, platform: &str, arch: &str) -> bool {
        self.platform.eq_ignore_ascii_case(platform) && arch_matches(&self.arch, arch)
    }
}

/// 清单版本比较：只比较 `x.y.z` 的数字段，缺段按 0。用于拒绝旧版远端清单。
pub fn version_at_least(candidate: &str, floor: &str) -> bool {
    fn key(version: &str) -> (u64, u64, u64) {
        let mut parts = version
            .split('.')
            .map(|part| part.trim().parse::<u64>().unwrap_or(0));
        (
            parts.next().unwrap_or(0),
            parts.next().unwrap_or(0),
            parts.next().unwrap_or(0),
        )
    }
    key(candidate) >= key(floor)
}

pub fn arch_matches(expected: &str, actual: &str) -> bool {
    let expected = expected.trim().to_ascii_lowercase();
    let actual = actual.trim().to_ascii_lowercase();
    expected.is_empty()
        || expected == "any"
        || expected == "universal"
        || expected == actual
        || matches!(
            (expected.as_str(), actual.as_str()),
            ("x64", "x86_64")
                | ("x86_64", "x64")
                | ("arm64", "aarch64")
                | ("aarch64", "arm64")
        )
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Layer {
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub total_size: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pack {
    pub id: String,
    #[serde(default)]
    pub name: String,
    pub languages: Vec<String>,
    pub files: Vec<String>,
    #[serde(default)]
    pub total_size: u64,
}

/// v1 的 bundle 结构，只用于反序列化旧清单。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bundle {
    pub id: String,
    #[serde(default)]
    pub languages: Vec<String>,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub total_size: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Asset {
    pub name: String,
    pub kind: String,
    #[serde(default)]
    pub size: u64,
    pub sha256: String,
    #[serde(default)]
    pub sources: Vec<String>,
}

impl Manifest {
    /// 编译期内置清单：解析失败属于构建错误，测试会覆盖。
    pub fn builtin() -> Self {
        Self::parse(BUILTIN_MANIFEST).expect("内置 OCR 清单损坏")
    }

    pub fn parse(text: &str) -> Option<Self> {
        let mut manifest: Self = serde_json::from_str(text).ok()?;
        manifest.normalize();
        manifest.is_valid().then_some(manifest)
    }

    /// 远端清单：6 秒超时、逐个源尝试，全部失败返回 `None`。
    pub fn fetch() -> Option<Self> {
        let builtin = Self::builtin();
        for url in MANIFEST_URLS {
            let Ok(response) = ureq::get(url).timeout(Duration::from_secs(6)).call() else {
                continue;
            };
            let Ok(text) = response.into_string() else {
                continue;
            };
            if let Some(manifest) = Self::parse(&text) {
                // 远端 v1 清单是旧版本遗留；内置 v2 已更新，不能被它降级覆盖。
                // 同 schema 的旧版本同理：新 App 内置的运行时层（Intel Mac / Linux）
                // 不能被远端上一版清单“降级”掉，否则这些平台会看不到运行时。
                if manifest.schema_version >= 2
                    && version_at_least(&manifest.version, &builtin.version)
                {
                    return Some(manifest);
                }
            }
        }
        None
    }

    /// 把 v1 的 bundles / kind 归一化成 v2 的三层结构；v2 只补默认值。
    fn normalize(&mut self) {
        if self.packs.is_empty() {
            self.packs = self
                .bundles
                .iter()
                .map(|bundle| Pack {
                    id: bundle.id.clone(),
                    name: bundle.id.clone(),
                    languages: bundle.languages.clone(),
                    files: bundle.files.clone(),
                    total_size: bundle.total_size,
                })
                .collect();
        }
        if self.shared.files.is_empty() {
            self.shared.files = self
                .files
                .iter()
                .filter(|asset| asset.kind == "det" || asset.kind == "cls")
                .map(|asset| asset.name.clone())
                .collect();
        }
        let sizes: HashMap<String, u64> = self
            .files
            .iter()
            .map(|asset| (asset.name.clone(), asset.size))
            .collect();
        match &mut self.runtime {
            RuntimeSpec::Single(layer) => {
                if layer.files.is_empty() {
                    layer.files = self
                        .files
                        .iter()
                        .filter(|asset| asset.kind == "runtime")
                        .map(|asset| asset.name.clone())
                        .collect();
                }
                layer.total_size = layer
                    .files
                    .iter()
                    .filter_map(|name| sizes.get(name))
                    .sum();
            }
            RuntimeSpec::Platforms(layers) => {
                for layer in layers {
                    layer.total_size = layer
                        .files
                        .iter()
                        .filter_map(|name| sizes.get(name))
                        .sum();
                }
            }
        }
        for pack in &mut self.packs {
            if pack.name.trim().is_empty() {
                pack.name = pack.id.clone();
            }
            if pack.total_size == 0 {
                pack.total_size = pack
                    .files
                    .iter()
                    .filter_map(|name| sizes.get(name))
                    .sum();
            }
        }
        self.shared.total_size = self
            .shared
            .files
            .iter()
            .filter_map(|name| self.asset(name))
            .map(|asset| asset.size)
            .sum();
    }

    /// 只做结构性校验：各层文件齐全、哈希是 64 位十六进制、体积非零、至少一个源。
    fn is_valid(&self) -> bool {
        if self.schema_version == 0
            || self.version.trim().is_empty()
            || self.files.is_empty()
            || self.runtime_all_files().is_empty()
            || self.packs.is_empty()
        {
            return false;
        }
        let valid_assets = self.files.iter().all(|file| {
            !file.name.trim().is_empty()
                && file.size > 0
                && file.sha256.len() == 64
                && file.sha256.chars().all(|c| c.is_ascii_hexdigit())
                && !file.sources.is_empty()
        });
        if !valid_assets {
            return false;
        }
        if !["det", "cls"].iter().all(|kind| self.asset(kind).is_some()) {
            return false;
        }
        self.runtime_all_files()
            .iter()
            .chain(self.shared.files.iter())
            .chain(self.packs.iter().flat_map(|pack| pack.files.iter()))
            .all(|name| self.asset_named(name).is_some())
            && self
                .packs
                .iter()
                .all(|pack| !pack.id.trim().is_empty() && !pack.languages.is_empty())
    }

    pub fn asset(&self, kind: &str) -> Option<&Asset> {
        self.files.iter().find(|file| file.kind == kind)
    }

    pub fn asset_named(&self, name: &str) -> Option<&Asset> {
        self.files.iter().find(|file| file.name == name)
    }

    /// 当前平台的运行时文件；没有匹配项时返回空（内置 OCR 不可用）。
    pub fn runtime_files(&self) -> Vec<String> {
        self.runtime_files_for(std::env::consts::OS, std::env::consts::ARCH)
    }

    pub fn runtime_size(&self) -> u64 {
        self.runtime_files()
            .iter()
            .filter_map(|name| self.asset_named(name))
            .map(|asset| asset.size)
            .sum()
    }

    fn runtime_files_for(&self, platform: &str, arch: &str) -> Vec<String> {
        match &self.runtime {
            // 旧版单层运行时只描述 Windows dll；其他平台不能误用。
            RuntimeSpec::Single(layer) => {
                if platform.eq_ignore_ascii_case("windows") {
                    layer.files.clone()
                } else {
                    Vec::new()
                }
            }
            RuntimeSpec::Platforms(layers) => layers
                .iter()
                .find(|layer| layer.matches(platform, arch))
                .map(|layer| layer.files.clone())
                .unwrap_or_default(),
        }
    }

    fn runtime_all_files(&self) -> Vec<String> {
        match &self.runtime {
            RuntimeSpec::Single(layer) => layer.files.clone(),
            RuntimeSpec::Platforms(layers) => {
                layers.iter().flat_map(|layer| layer.files.iter().cloned()).collect()
            }
        }
    }

    pub fn pack(&self, id: &str) -> Option<&Pack> {
        self.packs.iter().find(|pack| pack.id == id)
    }

    /// 默认语言包：优先 v5 的 cjk（中英日繁），否则第一个。
    pub fn default_pack(&self) -> Option<&Pack> {
        self.pack("cjk").or_else(|| self.packs.first())
    }

    /// 语言族 → 包：按清单顺序找第一个覆盖它的包。
    pub fn pack_for_language(&self, language: &str) -> Option<&Pack> {
        let family = language.split('-').next().unwrap_or(language);
        self.packs.iter().find(|pack| {
            pack.languages
                .iter()
                .any(|candidate| candidate == "*" || candidate == family)
        })
    }

    /// 指定语言包需要的全部资产（运行时 + 共享 + 各包），去重后保持声明顺序。
    pub fn assets_for(&self, pack_ids: &[String]) -> Vec<Asset> {
        let runtime = self.runtime_files();
        let mut names = BTreeSet::new();
        for name in runtime
            .iter()
            .chain(self.shared.files.iter())
            .chain(
                self.packs
                    .iter()
                    .filter(|pack| pack_ids.iter().any(|id| id == &pack.id))
                    .flat_map(|pack| pack.files.iter()),
            )
        {
            names.insert(name.clone());
        }
        names
            .into_iter()
            .filter_map(|name| self.asset_named(&name).cloned())
            .collect()
    }

    pub fn total_size_for(&self, pack_ids: &[String]) -> u64 {
        self.assets_for(pack_ids)
            .iter()
            .map(|asset| asset.size)
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_manifest_is_v2_and_valid() {
        let manifest = Manifest::builtin();
        assert_eq!(manifest.schema_version, 2);
        assert!(manifest.pack("cjk").is_some());
        assert!(manifest.pack("ko").is_some());
        assert!(manifest.asset("det").is_some());
        assert!(manifest.asset("cls").is_some());
        assert!(manifest.asset_named("onnxruntime.dll").is_some());
    }

    #[test]
    fn malformed_manifests_are_rejected() {
        assert!(Manifest::parse("{}").is_none());
        assert!(Manifest::parse("not json").is_none());
        let mut manifest = Manifest::builtin();
        manifest.files[0].sha256 = "abc".into();
        assert!(Manifest::parse(&serde_json::to_string(&manifest).unwrap()).is_none());
    }

    #[test]
    fn language_families_are_matched_across_packs() {
        let manifest = Manifest::builtin();
        assert!(manifest.pack_for_language("zh-Hans").is_some());
        assert!(manifest.pack_for_language("en-US").is_some());
        assert!(manifest.pack_for_language("ja").is_some());
        assert!(manifest.pack_for_language("de").is_some());
        assert!(manifest.pack_for_language("xx").is_none());
    }

    #[test]
    fn runtime_assets_are_selected_by_platform() {
        let manifest = Manifest::builtin();
        assert_eq!(
            manifest.runtime_files_for("windows", "x86_64"),
            vec!["onnxruntime.dll"]
        );
        assert_eq!(
            manifest.runtime_files_for("macos", "aarch64"),
            vec!["libonnxruntime.dylib"]
        );
        // Intel Mac 停在 onnxruntime 1.23.2，文件与 arm64 不同名，不能互相顶替。
        assert_eq!(
            manifest.runtime_files_for("macos", "x86_64"),
            vec!["libonnxruntime-x86_64.dylib"]
        );
        assert_eq!(
            manifest.runtime_files_for("linux", "x86_64"),
            vec!["libonnxruntime.so"]
        );
        // 没有发布 Linux arm64 运行时：宁可判定不可用，也不让安装后加载失败。
        assert!(manifest.runtime_files_for("linux", "aarch64").is_empty());
    }

    #[test]
    fn arch_aliases_match_x64_and_arm64_spellings() {
        assert!(arch_matches("x64", "x86_64"));
        assert!(arch_matches("arm64", "aarch64"));
        assert!(arch_matches("universal", "aarch64"));
        assert!(arch_matches("", "x86_64"));
        assert!(!arch_matches("arm64", "x86_64"));
    }

    #[test]
    fn an_older_remote_manifest_cannot_downgrade_the_builtin_runtime_layers() {
        assert!(version_at_least("2.0.0", "2.0.0"));
        assert!(version_at_least("2.1.0", "2.0.0"));
        assert!(version_at_least("2.10.0", "2.9.0"));
        assert!(!version_at_least("2.0.0", "2.1.0"));
        assert!(!version_at_least("1.9.9", "2.0.0"));
    }

    #[test]
    fn a_v1_manifest_is_normalized_into_runtime_shared_and_packs() {
        let v1 = r#"{
            "schema_version": 1,
            "version": "1.0.0",
            "bundles": [{"id":"zh_en","languages":["zh","en"],"files":["det.onnx","rec.onnx","cls.onnx","rt.dll"],"total_size":40}],
            "files": [
              {"name":"det.onnx","kind":"det","size":10,"sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","sources":["https://example.com/det"]},
              {"name":"rec.onnx","kind":"rec","size":20,"sha256":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","sources":["https://example.com/rec"]},
              {"name":"cls.onnx","kind":"cls","size":5,"sha256":"cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc","sources":["https://example.com/cls"]},
              {"name":"rt.dll","kind":"runtime","size":5,"sha256":"dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd","sources":["https://example.com/rt"]}
            ]
        }"#;
        let manifest = Manifest::parse(v1).expect("v1 应可迁移");
        assert_eq!(manifest.runtime_files(), vec!["rt.dll"]);
        assert_eq!(manifest.shared.files.len(), 2);
        assert_eq!(manifest.packs[0].id, "zh_en");
        assert_eq!(manifest.total_size_for(&["zh_en".into()]), 40);
    }

    #[test]
    fn selecting_one_pack_does_not_include_other_packs() {
        let manifest = Manifest::builtin();
        let cjk = manifest.assets_for(&["cjk".into()]);
        let all = manifest.assets_for(&["cjk".into(), "latin".into()]);
        assert!(cjk.iter().all(|asset| !asset.name.contains("latin")));
        assert!(all.iter().any(|asset| asset.name.contains("latin")));
        assert!(manifest.total_size_for(&["cjk".into()]) < manifest.total_size_for(&["cjk".into(), "latin".into()]));
    }
}
