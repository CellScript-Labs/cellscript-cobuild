# Attribution

The new code in this repository is licensed under [MIT](LICENSE). Existing works and external dependencies retain their own notices and terms.

Transaction Co-Build is the work of Cryptape, including xjd, Mohanson and Quake Wang. See [the reference tree](https://github.com/cryptape/ckb-transaction-cobuild-poc/tree/e29514f9b1206b40f2bbc7b97e86c6f35373b0b0) and the [author history](https://github.com/cryptape/ckb-transaction-cobuild-poc/commits/e29514f9b1206b40f2bbc7b97e86c6f35373b0b0). No repository-wide license found at this pin.

The test harness imports the pinned compiler's measurement and memory observer code under the [CellScript Core Team MIT notice](licenses/CellScript-MIT). The experiment does not redistribute the upstream contract source or binaries.

The proof of concept contains Rust contracts, a separate message library, Molecule schemas and a client dApp. The raw four-byte experiment covers only the demo predicate.

The signed replay reuses local integration-chain helpers from the [Spore study](https://github.com/CellScript-Labs/cellscript-spore/tree/15677f9d8ca6ebff45249790265cc818da2a6539/node), copyright (c) 2026 CellScript Grand Translation Programme contributors, under the [same MIT license](LICENSE). The independent message and signing implementation follows the pinned Co-Build wire protocol. The two Rust Lock demos and Type demo are built from separate upstream checkouts at test time. The Lock builds resolve [ckb-auth-rs](https://github.com/nervosnetwork/ckb-auth/tree/df6e9ef0e7ef3c83b6165e1ba180bf5a84a882ad). The pinned PoC supplies the external auth binary and secp256k1 data. Their provenance and licenses remain with their respective authors. No upstream executable or external cryptography table is included in the signed receipts.

The [Spore mint witness](tests/support/spore-mint.hex) is an unchanged hex field from `original.minted.tx.witnesses[1]` in [the independent Spore trial](https://github.com/CellScript-Labs/cellscript-spore/blob/0b7f274e96835a557390e82364fc6bd7929c5b91/docs/signed.json). It was generated for the programme on a disposable chain. The [MIT notice](LICENSE) for that project is identical to the one here.

The joint study checks out [cellscript-spore](https://github.com/CellScript-Labs/cellscript-spore/tree/66530d393e85634699f8443100c0ab41577b2ab3) under its [MIT license](https://github.com/CellScript-Labs/cellscript-spore/blob/66530d393e85634699f8443100c0ab41577b2ab3/LICENSE). It uses the pinned project's wire encoder and build tools. [Spore](https://github.com/sporeprotocol/spore-contract/tree/9e577ea6b5f2fb9cbf555e9e86effcc037c78039) belongs to Team Spore Protocol and its contributors. See the [upstream license](https://github.com/sporeprotocol/spore-contract/blob/9e577ea6b5f2fb9cbf555e9e86effcc037c78039/LICENSE). The original programs are built separately. The joint receipts contain generated transaction data with the code payloads omitted.

The [cross-project signing inventory](docs/SIGNING_COVERAGE.md) links to MIT-licensed Grand Translation test projects by [exact commit](docs/signing-corpus.json). The optional comparison reads generated receipts and records group identities and signing digests. Each independent project retains the original author's notices, licenses and build instructions.
