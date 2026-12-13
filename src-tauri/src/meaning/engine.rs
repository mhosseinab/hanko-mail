//! Turns texts into vectors.

use std::path::Path;
use std::sync::Arc;

use rten::{ModelOptions, NodeId, RunOptions, ThreadPool};
use rten_tensor::prelude::*;
use rten_tensor::Tensor;
use tokenizers::{Tokenizer, TruncationParams};

use super::models::{Kind, Model};
use super::vector::pack;
use crate::error::Result;

/// What the models were trained on at most. The rest of a longer text is left out.
const MAX_TOKENS: usize = 512;

/// True for a processor on which indexing takes ten times as long or more (no AVX2: before about
/// 2013, and some low-cost ones later). The models do run on it.
pub fn slow_processor() -> bool {
    #[cfg(target_arch = "x86_64")]
    return !(is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") && is_x86_feature_detected!("f16c"));
    #[cfg(not(target_arch = "x86_64"))]
    false
}

/// A loaded model.
pub struct Embedder {
    model: Model,
    tokenizer: Tokenizer,
    body: Body,
}

enum Body {
    Network { network: Box<rten::Model>, inputs: Vec<(NodeId, Input)>, output: NodeId, pool: Arc<ThreadPool> },
    Table { vectors: Vec<f32>, unknown: Option<u32> },
}

#[derive(Clone, Copy)]
enum Input { Tokens, Mask, Types }

impl Embedder {
    /// Load the model that `download` put under `root`. `threads` is how many processor cores it
    /// may use at once.
    pub fn load(model: &Model, root: &Path, threads: usize) -> Result<Embedder> {
        let folder = model.folder(root);
        let mut tokenizer = Tokenizer::from_file(model.tokenizer.within(&folder))?;
        tokenizer.with_padding(None);
        tokenizer.with_truncation(Some(TruncationParams { max_length: MAX_TOKENS, ..Default::default() }))?;
        let file = model.model.within(&folder);
        let body = match model.kind {
            Kind::Network => network(&file, threads)?,
            Kind::Table => Body::Table { vectors: table(&file)?, unknown: tokenizer.token_to_id("[UNK]") },
        };
        Ok(Embedder { model: *model, tokenizer, body })
    }

    pub fn embed_query(&self, text: &str) -> Result<Vec<i8>> {
        self.embed(self.model.query_prefix, text)
    }

    /// One vector per passage, in the same order.
    pub fn embed_passages(&self, texts: &[&str]) -> Result<Vec<Vec<i8>>> {
        // One at a time: the numbers of a text in a batch would depend on the others in it, and
        // the network already uses every thread it may.
        texts.iter().map(|text| self.embed(self.model.passage_prefix, text)).collect()
    }

    fn embed(&self, prefix: &str, text: &str) -> Result<Vec<i8>> {
        let text = format!("{prefix}{text}");
        let length = self.model.length;
        let vector = match &self.body {
            Body::Network { network, inputs, output, pool } => {
                let tokens = self.tokenizer.encode_fast(text, true)?;
                let ids = tokens.get_ids();
                // Nothing is padded, so every token counts and the mask is all ones.
                let inputs = inputs.iter().map(|(node, input)| {
                    let numbers: Vec<i32> = match input {
                        Input::Tokens => ids.iter().map(|id| *id as i32).collect(),
                        Input::Mask => vec![1; ids.len()],
                        Input::Types => vec![0; ids.len()],
                    };
                    (*node, Tensor::from_data(&[1, ids.len()], numbers).into())
                });
                let options = RunOptions::default().with_thread_pool(Some(pool.clone()));
                let [states] = network.run_n(inputs.collect(), [*output], Some(options))?;
                let states: Tensor<f32> = states.into_tensor().ok_or("The model gave something else than numbers.")?;
                if states.shape() != [1, ids.len(), length] {
                    return Err("The model gave vectors of another length.".into());
                }
                mean(states.to_vec().chunks(length), length)
            }
            Body::Table { vectors, unknown } => {
                let tokens = self.tokenizer.encode_fast(text, false)?;
                let known = tokens.get_ids().iter().filter(|id| Some(**id) != *unknown);
                mean(known.filter_map(|id| vectors.chunks(length).nth(*id as usize)), length)
            }
        };
        Ok(pack(&vector))
    }
}

/// The mean of `rows`, each `length` numbers.
fn mean<'a>(rows: impl Iterator<Item = &'a [f32]>, length: usize) -> Vec<f32> {
    let mut sum = vec![0f32; length];
    let mut count = 0f32;
    for row in rows {
        count += 1.0;
        sum.iter_mut().zip(row).for_each(|(sum, n)| *sum += n);
    }
    sum.iter_mut().for_each(|n| *n /= count.max(1.0));
    sum
}

fn network(file: &Path, threads: usize) -> Result<Body> {
    // Weights laid out once for this processor: a question takes half the time, for 20 MB of memory.
    let network = Box::new(ModelOptions::with_all_ops().prepack_weights(true).load_file(file)?);
    let mut inputs = Vec::new();
    for id in network.input_ids() {
        let input = match network.node_info(*id).and_then(|node| node.name()) {
            Some("input_ids") => Input::Tokens,
            Some("attention_mask") => Input::Mask,
            Some("token_type_ids") => Input::Types,
            _ => return Err("The model asks for something unknown.".into()),
        };
        inputs.push((*id, input));
    }
    let output = network.node_id("last_hidden_state")?;
    let pool = Arc::new(ThreadPool::with_num_threads(threads));
    Ok(Body::Network { network, inputs, output, pool })
}

/// The numbers of a safetensors file that holds one table: the length of a JSON head, the head,
/// then the table, row by row.
fn table(file: &Path) -> Result<Vec<f32>> {
    let bytes = std::fs::read(file)?;
    let (length, rest) = bytes.split_first_chunk::<8>().ok_or("The model file is too short.")?;
    let length = usize::try_from(u64::from_le_bytes(*length))?;
    let (head, data) = rest.split_at_checked(length).ok_or("The model file is too short.")?;
    let head: serde_json::Value = serde_json::from_slice(head)?;
    if head["embeddings"]["dtype"] != "F32" || head["embeddings"]["data_offsets"] != serde_json::json!([0, data.len()]) {
        return Err("The model file is of an unknown form.".into());
    }
    Ok(data.as_chunks().0.iter().map(|b| f32::from_le_bytes(*b)).collect())
}

#[cfg(test)]
pub(super) mod tests {
    use sha2::{Digest, Sha256};

    use super::*;
    use crate::meaning::models::{File, MODELS};
    use crate::meaning::vector::score;

    /// A made-up table model of two numbers: "cat" and "kitten" point one way, "tax" another.
    pub(in crate::meaning) fn tiny(name: &str) -> (std::path::PathBuf, Model) {
        let tokenizer = r#"{"version":"1.0","truncation":null,"padding":null,"added_tokens":[],"normalizer":null,
            "pre_tokenizer":{"type":"Whitespace"},"post_processor":null,"decoder":null,
            "model":{"type":"WordLevel","vocab":{"[UNK]":0,"cat":1,"kitten":2,"tax":3},"unk_token":"[UNK]"}}"#;
        let header = r#"{"embeddings":{"dtype":"F32","shape":[4,2],"data_offsets":[0,32]}}"#;
        let mut table = (header.len() as u64).to_le_bytes().to_vec();
        table.extend(header.bytes());
        for n in [9f32, 9.0, 1.0, 0.0, 0.5, 0.0, 0.0, 1.0] {
            table.extend(n.to_le_bytes());
        }
        let file = |path, bytes: &[u8]| File {
            path,
            size: bytes.len() as u64,
            sha256: Box::leak(format!("{:x}", Sha256::digest(bytes)).into_boxed_str()),
        };
        let root = std::env::temp_dir().join(format!("embed-{}-{name}", std::process::id()));
        let model = Model { length: 2, model: file("model.safetensors", &table), tokenizer: file("tokenizer.json", tokenizer.as_bytes()), ..MODELS[0] };
        let folder = model.folder(&root);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(model.tokenizer.within(&folder), tokenizer).unwrap();
        std::fs::write(model.model.within(&folder), table).unwrap();
        (root, model)
    }

    #[test]
    fn a_table_model_takes_the_mean_of_the_words_it_knows() {
        let (root, model) = tiny("mean");
        let it = Embedder::load(&model, &root, 1).unwrap();
        assert_eq!(it.embed_query("cat").unwrap(), [127, 0]);
        assert_eq!(it.embed_query("cat tax").unwrap(), [127, 127]);
        assert_eq!(it.embed_query("cat zebra").unwrap(), [127, 0]);
        assert_eq!(it.embed_query("zebra").unwrap(), [0, 0]);
        assert_eq!(it.embed_query("").unwrap(), [0, 0]);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_question_finds_a_text_that_shares_no_word_with_it() {
        let (root, model) = tiny("meaning");
        let it = Embedder::load(&model, &root, 1).unwrap();
        let all = it.embed_passages(&["tax", "cat"]).unwrap();
        let asked = it.embed_query("kitten").unwrap();
        assert!(score(&asked, &all[1]).unwrap() > 0.9 && score(&asked, &all[0]).unwrap() < 0.1);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_damaged_model_is_an_error() {
        let (root, model) = tiny("damaged");
        let file = model.model.within(&model.folder(&root));
        for bytes in [&b""[..], b"\xff\xff\xff\xff\xff\xff\xff\xff", b"\x02\0\0\0\0\0\0\0{}"] {
            std::fs::write(&file, bytes).unwrap();
            assert!(Embedder::load(&model, &root, 1).is_err());
        }
        let network = Model { kind: Kind::Network, ..model };
        assert!(Embedder::load(&network, &root, 1).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_mean_is_taken_number_by_number() {
        assert_eq!(mean([1.0, 2.0, 3.0, 6.0].chunks(2), 2), [2.0, 4.0]);
        assert_eq!(mean([].chunks(2), 2), [0.0, 0.0]);
    }

    /// Needs the real files: EMBED_MODELS is the folder `download` was given.
    #[test]
    #[ignore]
    fn the_real_models_find_by_meaning() {
        let root = std::env::var("EMBED_MODELS").expect("EMBED_MODELS is not set");
        let mails = [
            "Your membership ends on 31 March. Renew at the front desk of the fitness studio.",
            "The boiler will be serviced on Tuesday between 8 and 10.",
            "Attached is the invoice for the garden chairs.",
        ];
        for model in MODELS {
            let it = Embedder::load(&model, Path::new(&root), 4).unwrap();
            let all = it.embed_passages(&mails).unwrap();
            let best = |question: &str| {
                let q = it.embed_query(question).unwrap();
                assert_eq!(q.len(), model.length);
                (0..mails.len()).max_by(|a, b| score(&q, &all[*a]).unwrap().total_cmp(&score(&q, &all[*b]).unwrap()))
            };
            assert_eq!(best("When does my gym contract expire?"), Some(0), "{}", model.id);
            assert_eq!(best("When is someone coming to look at the heating?"), Some(1), "{}", model.id);
            if model.kind == Kind::Network {
                assert_eq!(best("Wann läuft mein Vertrag im Fitnessstudio aus?"), Some(0), "{}", model.id);
                assert_eq!(best("ガーデンチェアの請求書はどこですか"), Some(2), "{}", model.id);
            }
            assert_eq!(it.embed_passages(&mails).unwrap(), all, "the same text gives the same vector");
        }
    }
}
