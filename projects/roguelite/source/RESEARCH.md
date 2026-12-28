# Research and design rationale

**Live research date: 2026-12-28.** Every URL below was resolved or its bibliographic record/abstract was checked live on that date through the publisher DOI, arXiv, OpenAlex, or the official model card. OpenAlex was used for discovery/metadata, not as evidence of method quality. Peer-reviewed venue and arXiv-only technical-report status are distinguished. No private Steam row was used for research, embedding construction, evaluation, or deployed data.

## 1. Product and algorithm goal

The useful combination is an **explicit-tier personal graph with two item views (curated mechanics and frozen public-text semantics), separate session intent, bounded retrieval, and a constrained hand reranker**. It fits one-user/on-device play because:

- explicit S–F placements are much stronger evidence than an inferred latent taste model;
- a small local catalogue does not justify multi-user matrix factorization, neural training, or a recommendation server;
- public item vectors can be computed once, audited, quantized and used by integer dot products in native Rust/WASM;
- curiosity, session reference and temporary negative intent can change a request without rewriting long-term preferences;
- bounded paths, family/mechanic caps and bridge contrast address fatigue without stochastic daily drift.

This is an adaptation of several research directions, not a reproduction of any cited system. “Hybrid v2” is an implementation version, not a claim of scientific novelty or real-world delight.

## 2. Verified local gaps before the change

The local source at `a837097` and the live pages at <https://shuffledseal.github.io/projects/roguelite/> and `/general.html` were inspected. General v2 did **already** implement median-relative engagement, vote/rank/rarity-weighted tags, Bayesian quality, non-diluting nearest references, MMR and within-library percentiles in `src/general.rs`; these were verified in code rather than inferred from marketing text.

| Roguelite v5 behavior | General strength / gap | Hybrid-v2 response |
|---|---|---|
| Four hand-weighted tier anchors; no leave-one-out self handling | General leaves the candidate out of its broad profile | All-anchor broad + nearest support, self excluded, deterministic ties |
| Raw Wilson/export score as a 0–1 quality term | General shrinks review fractions with 200-prior reviews | Same evidence-aware Bayesian approach, retaining tiers as the primary signal |
| Playtime only a tiny `ln(hours+1)` candidate tiebreak | General has robust median-relative engagement and confidence | Weak play anchors with robust transforms; never infer explicit tiers from them |
| Hand-set distinctive weights, no corpus IDF | General has IDF/rarity and reliability | Bounded IDF adjustment on curated mechanic weights |
| Editorial pairs plus pairwise cosine | General nearest-reference explanations | Symmetric sparse item graph, direct and capped two-hop evidence |
| No MMR; near-identical top contenders possible | General bounded MMR | Retrieval union plus constrained MMR, family/near-duplicate and top-four mechanic limits |
| Match score only | General exposes empirical library percentiles | Keep roguelite heuristic match score and add a separately labelled `percentile` |
| Maximum-distance contrast can be an unrelated outlier | General has no contrast lane | Purposeful bridge contrast with shared and differing evidence |
| Tier-only global intent | General play history, but no session controls | URL-local curiosity and More/Less-like-this; no new saved preference schema |
| Reasons cite tiers but little uncertainty/tradeoff detail | General names played reference/shared tags | Evidence level/path, real shared mechanics, semantic assist and concrete tradeoffs |

The standalone board, its tier order/storage/shuffle, the pixel-sky presentation, CSV flow, and General v2 ranking algorithm were not replaced.

## 3. Current research: 2026 and 2025

### 3.1 Generative retrieval, semantic IDs and diffusion

| Primary source | Actual contribution | Decision for this app / limitation |
|---|---|---|
| **Lingyu Mu, Hao Deng, Haibo Xing, Jinxin Hu, Yu Zhang, Xiaoyi Zeng, Jing Zhang (2026), “MDGR: Masked Diffusion Generative Recommendation,” RecSys 2026.** [DOI](https://doi.org/10.1145/3773078.3831862) | Parallel codebook, temporal/sample masking and two-stage parallel semantic-ID decoding; reports public/industrial experiments. | Rejected for runtime: it assumes learned semantic IDs, interaction supervision and diffusion training. Those assets/data do not exist locally. Its parallel/efficiency motivation does not justify an opaque model here. |
| **Junchen Fu, Xuri Ge, Alexandros Karatzoglou, Ioannis Arapakis, Suzan Verberne, Joemon M. Jose, Zhaochun Ren (2026), “Differentiable Semantic ID for Generative Recommendation,” SIGIR 2026.** [DOI](https://doi.org/10.1145/3805712.3809641) | DIGER aligns indexing and recommendation gradients and uses decayed Gumbel noise to reduce codebook collapse. | Not implemented: no recommendation-loss training set or codebook. This paper is evidence that frozen content quantization alone is not a trained recommender, not evidence that int8 scalar vectors are semantic IDs. |
| **Yupeng Hou, Haven Kim, Clark Mingxuan Ju, Eduardo Escoto, Neil Shah, Julian McAuley (2026), “Expressiveness Limits of Autoregressive Semantic ID Generation in Generative Recommendation,” arXiv preprint.** [arXiv:2605.06331](https://arxiv.org/abs/2605.06331), [DOI](https://doi.org/10.48550/arXiv.2605.06331) | Analyzes tree-induced probability coupling and introduces latent-token-conditioned decoding trees (Latte). | A reason not to adopt semantic-ID generation merely because it is current. No peer-reviewed venue is asserted; no sequence generator was added. |
| **Wuchao Li, Rui Huang, Haijun Zhao, Chi Liu, Kai Zheng, Qi Liu, Na Mou, Guorui Zhou, Defu Lian, Yang Song, Wentian Bao, Enyun Yu, Wenwu Ou (2025), “DimeRec: A Unified Framework for Enhanced Sequential Recommendation via Generative Diffusion Models,” WSDM 2025.** [DOI](https://doi.org/10.1145/3701551.3703555) | Combines stationary guidance and diffusion aggregation for non-stationary sequential histories and diversity. | Rejected: CSV totals and one current reference are not ordered interaction sequences. No diffusion runtime/training or fabricated session history. |
| **Yupeng Hou, Jiacheng Li, Ashley Shin, Jinsung Jeon, Abhishek Santhanam, Wei Ping Shao, Kaveh Hassani, Ning Yao, Julian McAuley (2025), “Generating Long Semantic IDs in Parallel for Recommendation,” KDD 2025.** [DOI](https://doi.org/10.1145/3711896.3736979) | Parallel generation of longer semantic IDs. | Surveyed as current generative retrieval; not transferable without the paper's learned item/interaction pipeline. |
| **Xinyu Lin, Chaoqun Yang, Wenjie Wang, Yongqi Li, Cunxiao Du, Fuli Feng, See-Kiong Ng, Tat-Seng Chua (2025), “Efficient Inference for Large Language Model-based Generative Recommendation,” ICLR 2025.** [arXiv:2410.05165](https://arxiv.org/abs/2410.05165), [DOI](https://doi.org/10.48550/arXiv.2410.05165) | AtSpeed aligns draft/target top-K sequences and relaxes verification for faster autoregressive recommendation. | Rejected rather than simulated: there is no target/draft LLM. Precomputing tiny item vectors removes runtime model inference altogether. |

### 3.2 Retrieval/reranking, controllability, intent and serendipity

| Primary source | Actual contribution | Adaptation / boundary |
|---|---|---|
| **Zidong Jia, Guofu Xie, Xiao Zhang (2026), “RecSoup: Efficient Model Merging Approach for Controllable Multi-Objective Recommendation,” CIKM 2026.** [arXiv:2610.21220](https://arxiv.org/abs/2610.21220), [DOI](https://doi.org/10.1145/3799682.3840938) | Prunes and merges objective-specific models with learned preference-to-coefficient mapping for inference-time tradeoff control. | Only the requirement of dynamic inference-time objective control transfers. Familiar/Balanced/Surprising changes explicit path/novelty/MMR constants; no model merging or claimed Pareto optimality is implemented. |
| **Zhenrui Yue, Huimin Zeng, Yueqi Wang, Julian McAuley, Dong Wang (2025), “Preference-Optimized Retrieval and Ranking for Efficient Multimodal Recommendation,” KDD 2025.** [DOI](https://doi.org/10.1145/3711896.3737088) | PRIME couples a lightweight retriever and multimodal LLM ranker, then uses ranker feedback to improve retrieval. | The local analogue is multi-neighbourhood retrieval followed by constrained scoring/reranking. There is no LMM, prompt, online optimization, or multimodal inference; the stages are deterministic Rust. |
| **Yunjia Xi, Muyan Weng, Wen Chen, Chao Yi, Dian Chen, Gaoyang Guo, Mao Zhang, Jian Wu, Yuning Jiang, Quan Liu, Yong Yu, Weinan Zhang (2025), “Bursting Filter Bubble: Enhancing Serendipity Recommendations with Aligned Large Language Models,” KDD 2025.** [DOI](https://doi.org/10.1145/3711896.3737199) | SERAL builds profiles, aligns serendipity judgments with human preferences and supports nearline adaptation. | Supports the *problem* of relevant-but-unexpected picks, not my formula's effectiveness. Bridge contrast requires an actual shared mechanic plus a meaningful difference; no human-alignment claim or online learning. |
| **Zhu Sun, Hongyang Liu, Xinghua Qu, Kaidong Feng, Yan Wang, Yew-Soon Ong (2024), “Large Language Models for Intent-Driven Session Recommendations,” SIGIR 2024.** [DOI](https://doi.org/10.1145/3626772.3657688) | Infers varying session intent and optimizes LLM prompts through self-reflection. | I use user-selected, transparent intent instead of inferring latent intent with an LLM. Current reference/avoid/mood/cap blend with, but do not overwrite, long-term tiers. |

### 3.3 On-device/private and multimodal work

| Primary source | Actual contribution | Adaptation / boundary |
|---|---|---|
| **Xin Xia, Hongzhi Yin, J. Shane Culpepper (2026), “On-Device Large Language Models for Sequential Recommendation,” WSDM 2026.** [DOI](https://doi.org/10.1145/3773966.3777961) | OD-LLM combines low-rank structural compression, tokenization normalization and progressive alignment for compressed on-device sequential models. | Supports taking resource limits seriously, not a claim that my int8 method is OD-LLM. No sequential LLM is shipped; 384 int8 values per known item are enough for local retrieval. |
| **Ruiqi Zheng, Liang Qu, Tong Chen, Kai Zheng, Yuhui Shi, Hongzhi Yin (2024), “Personalized Elastic Embedding Learning for On-Device Recommendation,” IEEE TKDE 2024.** [DOI](https://doi.org/10.1109/TKDE.2024.3361562) | PEEL creates memory-budget-specific personalized embedding blocks after global/local training. | No user training or personalized public asset is performed. The transferable constraint is compact bounded local representations and fixed compute. |
| **Jianyang Zhai, Zi-Feng Mai, Chang-Dong Wang, Feidiao Yang, Xiawu Zheng, Hui Li, Yonghong Tian (2025), “Multimodal Quantitative Language for Generative Recommendation,” ICLR 2025.** [arXiv:2504.05314](https://arxiv.org/abs/2504.05314), [DOI](https://doi.org/10.48550/arXiv.2504.05314) | Quantized multimodal item representations for generative recommendation. | Not implemented: artwork has separate/unclear redistribution rights and adds no locally demonstrated benefit. Text-only public descriptions are sufficient for the evaluated prototype. |
| **Maria Lucia Fioretti, Nicola Laterza, Alessia Preziosa, Daniele Malitesta, Claudio Pomo, Fedelucio Narducci, Tommaso Di Noia (2025), “How Powerful are LLMs to Support Multimodal Recommendation? A Reproducibility Study of LLMRec,” RecSys 2025.** [DOI](https://doi.org/10.1145/3705328.3748154) | Reproducibility study of LLM-augmented multimodal recommendation. | A caution against assuming modality/model scale implies local value. No image embedding assets or remote model calls were added. |

## 4. Current research: 2024 foundations for the implemented prototype

| Primary source | Actual contribution | Adaptation / limitation |
|---|---|---|
| **Luke Merrick, Danmei Xu, Gaurav Nuti, Daniel Campos (2024), “Arctic-Embed: Scalable, Efficient, and Accurate Text Embedding Models,” arXiv technical report.** [arXiv:2405.05374](https://arxiv.org/abs/2405.05374), [DOI](https://doi.org/10.48550/arXiv.2405.05374) | Training/data recipe and ablations for the 22M–334M-parameter Arctic-Embed family. | Directly supplies the frozen public-text representation model. Its MTEB results do **not** establish game-recommendation quality; local proxy and final ablations are required. No peer-reviewed venue is claimed. |
| **Qijiong Liu, Nuo Chen, Tetsuya Sakai, Xiao-Ming Wu (2024), “ONCE: Boosting Content-based Recommendation with Both Open- and Closed-source Large Language Models,” WSDM 2024.** [DOI](https://doi.org/10.1145/3616855.3635845) | Uses open-model deep layers as content encoders and closed models for token-level enrichment; evaluates content recommendation. | Supports offline content encoders. I use neither closed APIs nor generated training text; only existing public title/description/tags are encoded. |
| **Qidong Liu, Xian Wu, Yejing Wang, Zijian Zhang, Feng Tian, Yefeng Zheng, Xiangyu Zhao (2024), “LLM-ESR: Large Language Models Enhancement for Long-tailed Sequential Recommendation,” NeurIPS 2024.** [DOI](https://doi.org/10.52202/079017-0839) | Adds semantic embeddings to sequential recommenders without LLM inference load and uses dual-view semantics/collaborative signals. | Motivates bounded semantic fusion with no runtime LLM. My second view is curated mechanics, not the paper's learned collaborative signal; no retrieval-augmented self-distillation or similar-user data exists. |
| **Xubin Ren, Wei Wei, Lianghao Xia, Lixin Su, Suqi Cheng, Junfeng Wang, Dawei Yin, Chao Huang (2024), “Representation Learning with Large Language Models for Recommendation” (RLMRec), WWW 2024.** [arXiv](https://arxiv.org/abs/2310.15950), [DOI](https://doi.org/10.1145/3589334.3645458) | Aligns LLM-empowered semantic profiles with collaborative representations through cross-view learning. | I keep views separate and bounded rather than claiming cross-view alignment. No mutual-information objective or user-item graph training is performed. |
| **Dan Zhang, Yangliao Geng, Wenwen Gong, Zhongang Qi, Zhiyu Chen, Xing Tang, Ying Shan, Yuxiao Dong, Jie Tang (2024), “RecDCL: Dual Contrastive Learning for Recommendation,” WWW 2024.** [DOI](https://doi.org/10.1145/3589334.3645533) | Batch-wise/feature-wise contrastive objectives for robust user/item representations. | Rejected for this data setting: there are no multi-user interaction edges or augmented user views. A deterministic item graph is not represented as RecDCL. |
| **Zirui Guo, Yanhua Yu, Yuling Wang, Kangkang Lu, Zixuan Yang, Liang Pang, Tat-Seng Chua (2024), “Information-Controllable Graph Contrastive Learning for Recommendation,” RecSys 2024.** [DOI](https://doi.org/10.1145/3640457.3688122) | Controls shared information between augmented graph views and addresses representation collapse. | Motivates limiting semantic dominance and graph spread, but no contrastive training is claimed. Direct evidence and capped two-hop paths remain inspectable. |
| **Jieming Zhu, Mengqun Jin, Qijiong Liu, Zexuan Qiu, Zhenhua Dong, Xiu Li (2024), “CoST: Contrastive Quantization based Semantic Tokenization for Generative Recommendation,” RecSys 2024.** [DOI](https://doi.org/10.1145/3640457.3688178) | Learns semantic tokens using item relationships and content for autoregressive generative retrieval. | Not implemented. My scalar int8 quantization is deliberately not called CoST, RQ-VAE, or semantic tokenization. |
| **Anima Singh, Trung Vu, Nikhil Mehta, Raghunandan Hulikal Keshavan, Maheswaran Sathiamoorthy, Yilin Zheng, Lichan Hong, Lukasz Heldt, Li Wei, Devansh Tandon, Ed H. Chi, Xinyang Yi (2024), “Better Generalization with Semantic IDs: A Case Study in Ranking for Recommendations,” RecSys 2024.** [DOI](https://doi.org/10.1145/3640457.3688190) | Frozen content embeddings + RQ-VAE semantic IDs improve new/long-tail item generalization in a large ranking system. | Relevant long-tail motivation, but the paper also cautions that content embeddings alone can lose memorization. Explicit local IDs/tiers remain authoritative. |
| **Jiaqi Zhai, Lucy Liao, Xing Liu, Yueming Wang, Rui Li, Xuan Cao, Leon Gao, Zhaojie Gong, Fangda Gu, Michael He, Yinghai Lu, Yu Shi (2024), “Actions Speak Louder than Words: Trillion-Parameter Sequential Transducers for Generative Recommendations,” ICML 2024.** [arXiv:2402.17152](https://arxiv.org/abs/2402.17152), [DOI](https://doi.org/10.48550/arXiv.2402.17152) | HSTU reformulates high-cardinality streaming actions as sequential transduction and evaluates very large generative recommenders. | Not suitable: one CSV has no ordered training actions, and huge model scaling is contrary to local/offline constraints. Session intent is explicit state, not a tiny imitation of HSTU. |
| **Chengkai Liu, Jianghao Lin, Jianling Wang, Hanzhou Liu, James Caverlee (2024), “Mamba4Rec: Towards Efficient Sequential Recommendation with Selective State Space Models,” arXiv preprint.** [arXiv:2403.03900](https://arxiv.org/abs/2403.03900), [DOI](https://doi.org/10.48550/arXiv.2403.03900) | Explores selective state-space blocks for efficient sequential recommendation. | Rejected for absent ordered histories; no peer-reviewed venue is asserted. No stochastic runtime sequence model. |
| **Aleksandr Vladimirovich Petrov (2024), “Effective and Efficient Transformer Models for Sequential Recommendation,” WSDM 2024.** [DOI](https://doi.org/10.1145/3616855.3635733) | Studies effectiveness/efficiency of sequential Transformer choices. | Reinforces that model choice needs the actual sequential task/data. It is not evidence for adding attention to aggregate playtime totals. |
| **Mohammadmehdi Naghiaei, Mahdi Dehghan, Hossein A. Rahmani, Javad Azizi, Mohammad Aliannejadi (2024), “Personalized Beyond-accuracy Calibration in Recommendation,” ICTIR 2024.** [DOI](https://doi.org/10.1145/3664190.3672507) | Personalizes beyond-accuracy calibration rather than assuming one global tradeoff. | Supports user-controlled objectives and measuring calibration separately. My trait-distribution L1 diagnostic is not a reproduction of their method. |

## 5. Game-specific and roguelike evidence

| Primary source | Actual contribution | Adaptation / limitation |
|---|---|---|
| **Xiping Li, Jianghong Ma, Kangzhe Liu, Shanshan Feng, Haijun Zhang, Yutong Wang (2024), “Category-based and Popularity-guided Video Game Recommendation: A Balance-oriented Framework” (CPGRec), WWW 2024.** [DOI](https://doi.org/10.1145/3589334.3645573) | Builds stricter game connections, connects diverse-category neighbours, uses popular nodes to amplify long-tail games and balances accuracy/diversity; evaluates on Steam data. | Directly supports strict item links plus diversity/popularity-bias evaluation. I did not import its player-game graph: source/data license and compatibility would need review, and personal player interactions cannot be synthesized from public metadata. My graph uses public mechanics/editorial/semantic evidence only. |
| **Xiping Li, Aier Yang, Jianghong Ma, Kangzhe Liu, Shanshan Feng, Haijun Zhang, Yi Zhao (2026), “CPGRec+: A Balance-Oriented Framework for Personalized Video Game Recommendations,” ACM TOIS 2026.** [DOI](https://doi.org/10.1145/3789264) | Adds preference-informed signed edge reweighting and LLM-generated player/game context to address over-smoothing and preference strength on two Steam datasets. | Reinforces bounded propagation and explicit negative evidence. I do not send personal preferences to an LLM or infer signed edges from playtime; explicit D/F and temporary Less-like-this remain distinct. |
| **Josiah D. Boucher, Yunus Doğan Telliel, Gillian Smith (2025), “Shifting Genres: Limits of Video Game Genre Taxonomy in Roguelikes,” FDG 2025.** [DOI](https://doi.org/10.1145/3723498.3723721) | Traces roguelike taxonomy and argues that procedural generation/permadeath are tools for variance and meaningful consequences rather than a sufficient fixed definition. | Supports preserving the curated roguelite catalogue and mechanic/run/meta progression distinctions rather than flattening it into General's `roguelite` tag. It does not validate any particular recommendation weight. |
| **Yue Wang, Yuliang Shi, Jihu Wang, Han Yu, Xinjun Wang, Zhongmin Yan, Fanyu Kong (2025), “Multimodal contrastive learning with hyperbolic geometry for KG-based game recommendation,” Knowledge and Information Systems.** [DOI](https://doi.org/10.1007/s10115-025-02536-w) | A current multimodal/KG game-recommendation direction. | Surveyed for coverage but not adapted without a locally available licensed KG/multimodal asset and evidence of value. No cover-based similarity is fabricated. |

## 6. Established foundations retained as baselines

Older work remains useful for definitions and simple inspectable baselines, but is not the entire innovation answer.

| Source | What it supports here | Limitation |
|---|---|---|
| Hu, Koren, Volinsky (2008), **Collaborative Filtering for Implicit Feedback Datasets**, ICDM. [DOI](https://doi.org/10.1109/ICDM.2008.22) | Implicit observations need confidence; playtime is not a explicit positive rating. | Their matrix factorization needs user-item training data absent here. |
| Rendle, Freudenthaler, Gantner, Schmidt-Thieme (2009), **BPR: Bayesian Personalized Ranking from Implicit Feedback**, UAI. [arXiv](https://arxiv.org/abs/1205.2618) | Ranking-oriented implicit-feedback objective; why BPR/MF is a baseline concept. | No pairwise training set or SGD at runtime; BPR was not implemented. |
| Deshpande, Karypis (2004), **Item-based top-N recommendation algorithms**, TOIS. [DOI](https://doi.org/10.1145/963770.963776) | Item-item neighbour recommendation and top-N ranking. | My edges are content/editorial, not fabricated collaborative co-occurrence. |
| Pazzani, Billsus (2007), **Content-Based Recommendation Systems**, The Adaptive Web. [DOI](https://doi.org/10.1007/978-3-540-72079-9_10) | Item features, user profile, cold-start strengths/weaknesses. | Text features can inherit metadata and popularity biases. |
| Robertson (2004), **Understanding inverse document frequency**, Journal of Documentation. [DOI](https://doi.org/10.1108/00220410410560582) | Theoretical basis for IDF; implemented formula and bounded use are documented in ALGORITHM. | IDF does not establish semantic relevance. |
| Carbonell, Goldstein (1998), **The Use of MMR, Diversity-Based Reranking for Reordering Documents and Producing Summaries**, SIGIR. [DOI](https://doi.org/10.1145/290941.291025) | Relevance/redundancy tradeoff used by the bounded reranker. | MMR can reduce relevance; actual no-rerank results are reported. |
| Vargas, Castells (2011), **Rank and relevance in novelty and diversity metrics**, RecSys. [DOI](https://doi.org/10.1145/2043932.2043955) | Novelty/diversity must be rank-aware and evaluated, not assumed. | Synthetic diversity is not user-perceived variety. |
| Steck (2018), **Calibrated Recommendations**, RecSys. [DOI](https://doi.org/10.1145/3240323.3240372) | Distribution calibration as a separate ranking objective. | My metric is a diagnostic, not personalized calibration proof. |
| Cremonesi, Koren, Turrin (2010), **Performance of recommender algorithms on top-N recommendation tasks**, RecSys. [DOI](https://doi.org/10.1145/1864708.1864721) | Top-N evaluation and the need for suitable metrics/baselines. | Fixture labels are not a substitute for held-out real interactions. |
| Järvelin, Kekäläinen (2002), **Cumulated gain-based evaluation of IR techniques**, TOIS. [DOI](https://doi.org/10.1145/582415.582418) | Discounted cumulative gain/nDCG definition. | The app uses linear synthetic gains; no probability calibration is implied. |
| Fouss, Pirotte, Renders, Saerens (2007), **Random-Walk Computation of Similarities Between Nodes of a Graph with Application to Collaborative Recommendation**, TKDE. [DOI](https://doi.org/10.1109/TKDE.2007.46) | Graph relationships can support recommendation. | I deliberately use at most two explicit content paths, not unbounded random walks or collaborative claims. |

Bayesian review quality uses the already implemented General-v2 empirical-Bayes shrinkage formula; it is not presented as a new technique or as a personal rating model.

## 7. Implemented modern prototype: exact asset contract

### Model and rights

- Model: `Snowflake/snowflake-arctic-embed-xs`, 22.6M parameters, 384 dimensions.
- Official card: <https://huggingface.co/Snowflake/snowflake-arctic-embed-xs> (accessed 2026-12-28).
- Immutable Hugging Face revision: `d8c86521100d3556476a063fc2342036d45c106f` (also returned by the live model API).
- License: **Apache-2.0**, <https://www.apache.org/licenses/LICENSE-2.0>. The card says commercial use is permitted.
- Paper: Merrick, Xu, Nuti, Campos (2024), linked above.
- The card reports mixed public/proprietary training data and self-reported MTEB results. No training corpus is redistributed, and no MTEB score is used as local evidence.

### Rebuild and preprocessing

`tools/build_semantic.py` uses the pinned maintainer-only packages in `tools/semantic-requirements.txt`. Hugging Face downloads happen only during this explicit offline maintenance command. For each public item:

```text
Title: NAME
Game description: EXISTING_PUBLIC_EDITORIAL_TEXT
Tags: EXISTING_PUBLIC_TAGS
```

Tokenizer truncation is 512; documents receive no query prefix. ONNX Runtime executes locally with one sequential CPU thread. The model card's CLS output is L2-normalized. The prototype subtracts the public-corpus mean to reduce template/anisotropy effects, renormalizes, then applies per-vector absmax int8 quantization with no zero-point. Input SHA-256 hashes, scales, quantized norms, exact revision and quantization error are checked in. Synthetic evaluation uses the same frozen model only on invented text and remains a separate asset.

No model weights, tokenizer, ONNX runtime, Python package, remote API or training process ships in the website. WASM performs only fixed-width integer dot products and deterministic scalar fusion. Unknown imported games have no vector and fall back honestly to mechanics/quality.

### Audit-driven correction and known failure

Raw short-description cosine was broad: for example, raw Hades neighbours included deckbuilding/tactics titles with little mechanical support. Mean removal reduced this generic similarity; Slay the Spire 2 remained Slay the Spire's strongest neighbour. On the 70 original public editorial-pair proxy, raw recall@5/MRR@5 were **0.164286/0.076310** and mean-centred quantized values **0.171429/0.084286**. These pairs were also curated input relationships, so this is a diagnostic of neighbourhood behavior, **not independent relevance evidence**. Mean absolute per-dimension quantization error was **0.000326029** on average and **0.000502092** for the worst item. Full lists and synthetic audits are reproducible artifacts.

Semantics contribute at most 10% when mechanical evidence exists, only 4%-scaled weak support without mechanics, and are separately labelled in explanations. Final no-semantic metrics decide whether the component is retained; the public proxy alone cannot justify it.

## 8. Deliberate rejections / future evidence needed

- **Matrix factorization, BPR, neural CF, graph contrastive training:** no multi-user interaction matrix, no user sequences, no legal/public collaborative game graph was available. Adding them would manufacture confidence and dependencies.
- **Generative/semantic-ID/autoregressive/diffusion recommenders:** require learned token/codebook/decoder and interaction supervision. Scalar quantization for size is not presented as these methods.
- **Runtime LLM/text inference or external embeddings:** unnecessary after offline item encoding, harmful to offline/privacy/size goals, and unavailable for unknown local titles without sending text away.
- **Multimodal cover embeddings:** unclear artwork redistribution rights and no measured need; text-only prototype is smaller and auditable.
- **Using shortlist as a hidden positive anchor:** rejected because shortlist is a queue and existing score-neutrality is intentional. It is included in the personal *view*, not treated as liking.
- **Completed = liked / dismissed = globally hated:** rejected. Completed/dismissed are exclusions; only explicit tiers and the user's temporary avoid control affect negative fit. Dismissed playtime is not used as an anchor.
- **Recent-recommendation history / daily anti-fatigue rotation:** not persisted in this version. Constrained hand diversity provides user-facing value without another local history schema. A future history feature needs evidence, bounded retention and deletion UX.
- **Stochastic exploration/training:** rejected. The same state/request is stable; the standalone board's seeded Shuffle is unchanged.

See `ALGORITHM.md` for formulas, `EVALUATION.md` for actual multi-objective results (including regressions), and `SOURCES.md` for asset/model attribution.
