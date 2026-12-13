//! The models on offer: what to download, pinned to the byte, and how each is used.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct File {
    /// Its path in the repository.
    pub path: &'static str,
    pub size: u64,
    /// SHA-256, in lower-case hex.
    pub sha256: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// A network (ONNX) that gives a vector per token; their mean is the text's.
    Network,
    /// A table with a vector per token (Model2Vec); their mean is the text's.
    Table,
}

/// Vectors can be compared only when `id`, `revision` and `length` are all the same.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Model {
    pub id: &'static str,
    /// On huggingface.co.
    pub repository: &'static str,
    pub revision: &'static str,
    pub model: File,
    pub tokenizer: File,
    pub kind: Kind,
    /// How many numbers a vector has.
    pub length: usize,
    /// What the model was trained to see before a question, and before a text that is searched.
    pub query_prefix: &'static str,
    pub passage_prefix: &'static str,
    pub languages: &'static str,
    pub licence: &'static str,
}

impl Model {
    /// Both files together, in bytes.
    pub fn size(&self) -> u64 {
        self.model.size + self.tokenizer.size
    }

    /// Its own folder under `root`. A new revision gets a new one, so an old file is never taken for it.
    pub fn folder(&self, root: &Path) -> PathBuf {
        root.join(format!("{}-{}", self.id, &self.revision[..8]))
    }
}

impl File {
    /// Where it lies in the model's folder.
    pub(crate) fn within(&self, folder: &Path) -> PathBuf {
        folder.join(self.path.rsplit('/').next().unwrap_or(self.path))
    }
}

/// The smallest first. multilingual-e5-base is left out: its 8-bit file finds no better than small's,
/// at twice the download and half the speed.
pub const MODELS: [Model; 3] = [
    Model {
        id: "basic",
        repository: "minishlab/potion-base-8M",
        revision: "bf8b056651a2c21b8d2565580b8569da283cab23",
        model: File {
            path: "model.safetensors",
            size: 30_236_760,
            sha256: "f65d0f325faadc1e121c319e2faa41170d3fa07d8c89abd48ca5358d9a223de2",
        },
        tokenizer: File {
            path: "tokenizer.json",
            size: 683_666,
            sha256: "e67e803f624fb4d67dea1c730d06e1067e1b14d830e2c2202569e3ef0f70bb50",
        },
        kind: Kind::Table,
        length: 256,
        query_prefix: "",
        passage_prefix: "",
        languages: "english",
        licence: "MIT",
    },
    Model {
        id: "standard",
        repository: "intfloat/multilingual-e5-small",
        revision: "614241f622f53c4eeff9890bdc4f31cfecc418b3",
        model: File {
            path: "onnx/model_qint8_avx512_vnni.onnx",
            size: 118_346_824,
            sha256: "dd476dd0c2514e9b9be83aeb3853fac0763e0bdf4a71645407587d77c48a2d88",
        },
        tokenizer: File {
            path: "tokenizer.json",
            size: 17_082_730,
            sha256: "0b44a9d7b51c3c62626640cda0e2c2f70fdacdc25bbbd68038369d14ebdf4c39",
        },
        kind: Kind::Network,
        length: 384,
        query_prefix: "query: ",
        passage_prefix: "passage: ",
        languages: "many",
        licence: "MIT",
    },
    Model {
        id: "advanced",
        repository: "intfloat/multilingual-e5-large",
        revision: "3d7cfbdacd47fdda877c5cd8a79fbcc4f2a574f3",
        model: File {
            path: "onnx/model_qint8_avx512_vnni.onnx",
            size: 561_845_741,
            sha256: "46f5d13dba7ade0160c67d346087d870162950882be17ff9319f873cf6fedff1",
        },
        tokenizer: File {
            path: "tokenizer.json",
            size: 17_082_660,
            sha256: "62c24cdc13d4c9952d63718d6c9fa4c287974249e16b7ade6d5a85e7bbb75626",
        },
        kind: Kind::Network,
        length: 1024,
        query_prefix: "query: ",
        passage_prefix: "passage: ",
        languages: "many",
        licence: "MIT",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_model_is_pinned_and_has_its_own_length() {
        let hex = |s: &str, n| s.len() == n && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        let mut lengths = Vec::new();
        for m in MODELS {
            assert!(hex(m.revision, 40) && hex(m.model.sha256, 64) && hex(m.tokenizer.sha256, 64));
            lengths.push(m.length);
        }
        lengths.dedup();
        assert_eq!(lengths.len(), MODELS.len());
    }

    #[test]
    fn each_revision_has_its_own_folder() {
        let now = MODELS[1];
        let later = Model { revision: "ffffffff22f53c4eeff9890bdc4f31cfecc418b3", ..now };
        assert_eq!(now.folder(Path::new("m")), Path::new("m/standard-614241f6"));
        assert_ne!(now.folder(Path::new("m")), later.folder(Path::new("m")));
    }
}
