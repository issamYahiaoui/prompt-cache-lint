## [0.12.0](https://github.com/issamYahiaoui/prompt-cache-lint/compare/v0.11.2...v0.12.0) (2026-12-22)

### Features

* **readers:** lint a directory of single-exchange tapes as one recording ([edd8d2e](https://github.com/issamYahiaoui/prompt-cache-lint/commit/edd8d2e9c63e9ca931b4e59eea1373187a7674c2))

## [0.11.2](https://github.com/issamYahiaoui/prompt-cache-lint/compare/v0.11.1...v0.11.2) (2026-12-18)

### Bug Fixes

* **deploy:** accept the canonical /report URL in the live report test ([1c0712f](https://github.com/issamYahiaoui/prompt-cache-lint/commit/1c0712f12ac437591c9f47fe355340d5c6418c3b))

## [0.11.1](https://github.com/issamYahiaoui/prompt-cache-lint/compare/v0.11.0...v0.11.1) (2026-12-17)

### Bug Fixes

* **deploy:** follow redirects in the smoke test ([99d671a](https://github.com/issamYahiaoui/prompt-cache-lint/commit/99d671aa21ad5e05165fdf37fea14a12fcaa98e0))

## [0.11.0](https://github.com/issamYahiaoui/prompt-cache-lint/compare/v0.10.0...v0.11.0) (2026-12-16)

### Features

* **action:** expose the HTML report as the html output ([c174b8f](https://github.com/issamYahiaoui/prompt-cache-lint/commit/c174b8fe7a92f897d6e00d07616fc27cb331e718))
* **cli:** write a self-contained HTML report with --format html ([7ffb5a6](https://github.com/issamYahiaoui/prompt-cache-lint/commit/7ffb5a6a2a54a43037dc7fe3a496307b0a96672f))
* **site:** publish the sample report as an HTML page ([3791f1f](https://github.com/issamYahiaoui/prompt-cache-lint/commit/3791f1f354e42c0b954af51ea7f67f52e7d38bdd))

## [0.10.0](https://github.com/issamYahiaoui/prompt-cache-lint/compare/v0.9.0...v0.10.0) (2026-12-15)

### Features

* **action:** pass requests-per-day through to the reports ([d59566c](https://github.com/issamYahiaoui/prompt-cache-lint/commit/d59566c7f6a9c20563306214ef8d4a1b9716d8db))
* **cli:** project monthly waste with --requests-per-day ([a34d4bb](https://github.com/issamYahiaoui/prompt-cache-lint/commit/a34d4bb1d9451453abd24e35e9179e8462841840))

## [0.9.0](https://github.com/issamYahiaoui/prompt-cache-lint/compare/v0.8.0...v0.9.0) (2026-12-14)

### Features

* **prices:** price Bedrock and Vertex AI model ids as their Claude API id ([973f344](https://github.com/issamYahiaoui/prompt-cache-lint/commit/973f3441a39c482f4c5c911935c1245bd153332c))
* **readers:** read Messages bodies sent through Bedrock and Vertex AI ([c21cf5a](https://github.com/issamYahiaoui/prompt-cache-lint/commit/c21cf5a3ff341c7eb0d6185ec26a0efb13c60036))

## [0.8.0](https://github.com/issamYahiaoui/prompt-cache-lint/compare/v0.7.0...v0.8.0) (2026-12-11)

### Features

* **cost:** price 1-hour cache writes ([a37fd37](https://github.com/issamYahiaoui/prompt-cache-lint/commit/a37fd37164b108aafbad8f088ca412ec5923bbd8))
* **readers:** keep the lifetime a cache breakpoint asks for ([2244761](https://github.com/issamYahiaoui/prompt-cache-lint/commit/224476193ab3543d26b60db9d9b6cd2bb923178d))

## [0.7.0](https://github.com/issamYahiaoui/prompt-cache-lint/compare/v0.6.0...v0.7.0) (2026-12-10)

### Features

* **action:** pass a conversation key with the group-by input ([dafecdc](https://github.com/issamYahiaoui/prompt-cache-lint/commit/dafecdc755274e0da3bc6020c2c187af6ef8fb72))
* **cli:** pair interleaved conversations with --group-by ([94b5149](https://github.com/issamYahiaoui/prompt-cache-lint/commit/94b5149e05a4f13aa98e12862467f77b2a88b848))
* **readers:** split a log into one stream per conversation key ([25d1902](https://github.com/issamYahiaoui/prompt-cache-lint/commit/25d1902f0021dcd79a2c70c107d09aa438450c51))

## [0.6.0](https://github.com/issamYahiaoui/prompt-cache-lint/compare/v0.5.0...v0.6.0) (2026-12-09)

### Features

* **action:** upload the SARIF report to code scanning when asked ([6de9f06](https://github.com/issamYahiaoui/prompt-cache-lint/commit/6de9f06d32f578d08dadedd2653e61fda5415297))
* add a SARIF 2.1.0 report for code scanning ([96cd279](https://github.com/issamYahiaoui/prompt-cache-lint/commit/96cd279eb554b80817e6f427dd365b6a85f520ff))
* report the line and column where each request starts ([d3dfef2](https://github.com/issamYahiaoui/prompt-cache-lint/commit/d3dfef2f63e346d4e0d009bc7b2570accdc89e63))
* **site:** publish the sample report as SARIF too ([185bdc0](https://github.com/issamYahiaoui/prompt-cache-lint/commit/185bdc04130bf48d669b57cf2a8fbf94dc7fbaa8))

## [0.5.0](https://github.com/issamYahiaoui/prompt-cache-lint/compare/v0.4.1...v0.5.0) (2026-12-08)

### Features

* accept known findings in a .thrift.toml config file ([490c5e8](https://github.com/issamYahiaoui/prompt-cache-lint/commit/490c5e8b3c3d7a1054c1b3ae54ea060df6be3089))
* **action:** pass a config file with the config input ([5337883](https://github.com/issamYahiaoui/prompt-cache-lint/commit/5337883ca1a9efee077e1cfaf114aae598f605a0))

## [0.4.1](https://github.com/issamYahiaoui/prompt-cache-lint/compare/v0.4.0...v0.4.1) (2026-12-07)

### Bug Fixes

* stop the deploy smoke test failing on a page it found ([3eee5a5](https://github.com/issamYahiaoui/prompt-cache-lint/commit/3eee5a510d7c007d6ea130e8103f4dd9f5ec8acb))

## [0.4.0](https://github.com/issamYahiaoui/prompt-cache-lint/compare/v0.3.3...v0.4.0) (2026-12-07)

### Features

* read OpenAI Responses API request bodies ([d545da4](https://github.com/issamYahiaoui/prompt-cache-lint/commit/d545da4a0d9ef4b85f40b5e62258e77ea50fe00b))

### Bug Fixes

* report a zero total as $0.0000, not $-0.0000 ([9b5b185](https://github.com/issamYahiaoui/prompt-cache-lint/commit/9b5b18595ff1af41aa2ebd53f5580602eef63463))

## [0.3.3](https://github.com/issamYahiaoui/prompt-cache-lint/compare/v0.3.2...v0.3.3) (2026-12-06)

### Bug Fixes

* take the shared stylesheet with the violet accent ([8c9d56e](https://github.com/issamYahiaoui/prompt-cache-lint/commit/8c9d56e8964123fd2af6a685a69338c66afdc298))

## [0.3.2](https://github.com/issamYahiaoui/prompt-cache-lint/compare/v0.3.1...v0.3.2) (2026-12-04)

### Bug Fixes

* **site:** put caption icons 16px in and match the Lint button to the select ([e1596a4](https://github.com/issamYahiaoui/prompt-cache-lint/commit/e1596a45fb1fc085e697d69b94aa431c5694f476))

## [0.3.1](https://github.com/issamYahiaoui/prompt-cache-lint/compare/v0.3.0...v0.3.1) (2026-12-03)

### Bug Fixes

* **release:** keep the playground lock file on the released version ([70a89e0](https://github.com/issamYahiaoui/prompt-cache-lint/commit/70a89e04e8e6505f67695ee1adf4ed59bec4fd7f))
* **site:** align the dropdown arrow and give chips a control border ([b21d306](https://github.com/issamYahiaoui/prompt-cache-lint/commit/b21d306a658a4d1e830387c5fb9d41e6060be2e7))

## [0.3.0](https://github.com/issamYahiaoui/prompt-cache-lint/compare/v0.2.0...v0.3.0) (2026-12-03)

### Features

* **playground:** compile the lint use case to WebAssembly ([635d4eb](https://github.com/issamYahiaoui/prompt-cache-lint/commit/635d4eb3f300e5938a838b172300d4fac534b3cf))
* **playground:** try Thrift in the browser at /playground/ ([e0d8737](https://github.com/issamYahiaoui/prompt-cache-lint/commit/e0d8737d0fc13d10105b5b5455506c6e7cab7808))
* **site:** black and white design for every page ([0e96406](https://github.com/issamYahiaoui/prompt-cache-lint/commit/0e964067a2847c6f4d34da93b66316d49c45cdcd))

## [0.2.0](https://github.com/issamYahiaoui/prompt-cache-lint/compare/v0.1.0...v0.2.0) (2026-12-02)

### Features

* count no cache loss below a model's minimum cacheable length ([a1a9a9e](https://github.com/issamYahiaoui/prompt-cache-lint/commit/a1a9a9eb8dddc960bd41803b081d7d1fe3a56ece))
* **prices:** minimum cacheable lengths in the 2026-12-02 table ([4de1485](https://github.com/issamYahiaoui/prompt-cache-lint/commit/4de1485e8165a8355828560280c8cfc2540e587a))

## [0.1.0](https://github.com/issamYahiaoui/prompt-cache-lint/compare/v0.0.0...v0.1.0) (2026-12-01)

### Features

* cache rules, byte-level diff and cost estimate ([bf6fbc4](https://github.com/issamYahiaoui/prompt-cache-lint/commit/bf6fbc4a87494d3ebe5bfb8b27401bfa4234af0b))
* GitHub Action wrapper ([e48eff8](https://github.com/issamYahiaoui/prompt-cache-lint/commit/e48eff8948ee8beb0575b88a3b3e4e5f22a6f408))
* request model with tape and JSON log readers ([4f6b850](https://github.com/issamYahiaoui/prompt-cache-lint/commit/4f6b85041efbb084bc6c66f7e6637c6184bf1cf3))
* terminal and JSON reports, exit codes and fixtures ([6a23d3b](https://github.com/issamYahiaoui/prompt-cache-lint/commit/6a23d3bbe5f4aada679a59f12261ce624380d652))

### Bug Fixes

* keep make test from running the benchmark ([5918c37](https://github.com/issamYahiaoui/prompt-cache-lint/commit/5918c375239d4a4c8581f0b73f25a67980567ecb))
* round estimated spend to a millionth of a dollar ([ecaf890](https://github.com/issamYahiaoui/prompt-cache-lint/commit/ecaf890781007ab29e510865e4ac096e63ab4116))

### Performance Improvements

* throughput benchmark over a synthetic corpus ([cf2c15b](https://github.com/issamYahiaoui/prompt-cache-lint/commit/cf2c15be1e74665582d7e6414e4d2214e1cafc96))

# Changelog

All notable changes are recorded here by semantic-release from conventional commits.
