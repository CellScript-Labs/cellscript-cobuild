# CellScript feedback · Transaction Co-Build

## Default build · 0.40 · 2026-12-14

All six entries use [3a591203](compiler.rev). [The message Type](docs/MESSAGES.md) matches all 25 upstream exits and transaction sizes. Its ELF is 4,784 bytes with 16 ProofPlan records. Both Type implementations run beside the [Spore pin](spore.rev) in two independent deployments. The [group traces](docs/JOINT.md) cover 24 application transactions, 104 groups and 120 rejected variants. Incorrect Spore claims and missing messages have one set of numeric expectations. Ordinary, placement, streaming, mixed and joint replays all check the rebuilt programs.

OTX verification requires the signed prefix for each implementation. Every mixed deployment checks both solo spending attempts. Removing either proof now fails replay. The original Locks and auth executable remain external. The earlier studies below use their own recorded revisions.

## Medium · Declare the signed field even for ordinary wallets

The [recorded rotations](research/checkpoint-review/) use one standard
wallet and four CPC members. Their earlier plans only named the slot,
relative offset and width. A raw witness uses a different offset origin.
At [7ccba5e20](https://github.com/CellScript-Labs/CellScript/commit/7ccba5e205329d34b6e612d484cc3821e41f7c92)
old writer literals fail to build until they name the field. The
[explicit field experiment](research/explicit-fields/) declares Lock on
every writer and checks both SDKs against a missing field and an
incorrect raw declaration. The recorded transaction bytes stay fixed.

## Measured · A correct digest can come from a different caller

At f5323133c run the [proof-dependent CPC replay](research/branch-review/).
Both calls use the same domain, spans and identity. Wallet review alone
returns equal digests and descriptors. Inspect the concrete probe before
dispatch and select the caller again after signing. The Rust adapter
checks the observed location and requires a complete trace. Across two
trials all 152 alternate selections failed. All 44 final observations
also rejected a report without a trace. This evidence requires a trusted
VM and separate verification of the signatures and final Script groups.

## Measured · Match the policy request when the wallet signs

The [execution review](research/execution-review/) at 4a38eb910 checks the
Type caller and digest for 196 local executions. The wallet signs its own
message after the policy is complete. The application must retain the first
policy request through partial signing, restoration and extension to check
the Type at this point. The review rejects a mismatched Script role. A
probe still requires confirmation on the final signed transaction.

## High · One reviewed digest can reach several independent verifiers

At 4b653752c run the [two-chain CPC replay](research/executed-cpc/).
Four approval calls for each rotation consume the same digest. Checking
the digest alone cannot establish which authority was tried, the proof
extent or the point of failure. Both replays observe 103, 96, 104 and 96
proof bytes in order. Replacing each proof separately stops after one,
two, three or four calls. The Type rejects all four with 48. The current
observer requires an unambiguous helper and an explicit policy mapping.
Keep signer and verifier identity separate from message identity.

## High · Wallet review disappeared when the verifier owned the message

At 995ca5b1a, generate a TypeScript builder for the [external approval](research/direct-approval/approval/).
The driver can construct a direct request but the SDK omits
`reviewSigningMessage` when the parent contains no packed hash operation.
2150ee262 makes host review available independently. The SDK still
omits the guest site list and site checks for this parent. The
[direct](research/direct-approval/) and [DER](research/direct-approval/der/)
replays reconstruct both wallet messages after growing a 21-byte extra
to 84, 90 or 91 bytes. Keep the signer, algorithm and exact verifier
binding in the application. A successful review alone grants no authority.

## High · Framing belongs to each read

At 7a95f19b0 a packed signing request could not insert a u32 before
its first range and a u64 before another. A local prefix could only
cover the first position. [The v4 replay](research/framed-approval/)
uses 995ca5b1a to check all three ranges. Without the empty middle frame
the intended approver and both wallet keys still recover, but the Type
rejects at exit 1. Check the admitted operation before dispatch and
again after resizing. The [rotation replay](research/framed-approval/cpc/)
keeps the policy's original unframed member message.

## High · Empty reads with explicit length bytes

With 7a95f19b0 a packed gather could hash a suffix but could not insert
a different width before each read. Splitting a final witness into 128,
zero and 8,065 bytes requires a u32 followed by two u64 lengths. Skipping
the zero-length payload also dropped eight signed bytes in a naive raw
gather. The [interleaved replay](research/interleaved-frames/) binds
all three exact offsets. Its signed runs check six accepted steps and
twelve refusals on the pinned node. The compiler also checks the
intermediate subtraction before allowing an offset increment. Preserve
the descriptor and verify signer authority separately.

## High · Signing operation and deployment identity

At 3dc1e234e the application selected a hash site. A valid argument
check by itself could not show that this site came from the transaction's
admitted builder. Try exchanging the Developer and Architect manifests
or using a full preparation's sites during a partial rotation. The
[7a95f19b0 replay](research/bound-builder/) requires both substitutions
to fail. It also checks a changed argument width and a different artifact
name. Keep the local bundle admission hash separate from the report.

## High · A matching digest can hide a changed domain length

At 7c593a89b the signer had to check the source literal independently.
Append a zero to the policy personalization and recompute the descriptor.
The hash still matches. A review against this program must reject the
longer literal. [The 3dc1e234e replay](research/typed-arguments/) now
rejects this change in Rust and both generated SDKs. It preserves the ELF
on two new deployments. Keep authenticating the site and checking the Type
Script hash, since a width constraint alone cannot identify the policy.

## Authoring v16 · Migration evidence

Two private-node deployments completed ten signed policy transactions and rejected 32 controls. CPC ELF size fell from 24,568 to 24,072 bytes. See the [pinned comparison and reproduction](research/authoring-v16/README.md). The scheduler now requires instance binding. Preserve the historical compiler pin when replaying earlier evidence.

## Large signed extras · High for signing coverage · Verified with two deployments

Reproduce with `./scripts/check.sh` and `research/mixed-bundle/stream/replay.sh`. [The signed comparison](research/mixed-bundle/stream/) uses compilers `1f465296` and `6e4438686` on the same source. Each Lock signs the full 8,193-byte tail. Changing its last byte under the original signature fails the Lock. A replacement signature over the changed tail passes that Lock and fails the Type digest check. Signed 8,194-byte material fails with Type exit 68. The original wallet path keeps 133 bytes in WitnessArgs. The original Co-Build path keeps 81 raw bytes at the group head and uses two extras of 44 and 8,193 bytes. Both permit spending the receipt alone with its material.

**Medium · Dynamic selector identity.** Compare the [two ProofPlan inventories](research/mixed-bundle/stream/proofs.json). Schema 79 called both hash inputs `Witness#0`. Schema 80 preserves the input count on the native path and `Witness#$tmp` for the input count plus one. Both EffectFacts projections expose the same seven context read classes. A wallet cannot derive the exact second-extra address, the length framing or the signing domain from these labels alone. Keep the resolved slot, domain, ordered bytes and lengths bound to the signer. The generated builders encode parameters. The [wallet and VM harness](node/src/placement/stream/replay.rs) checks signatures separately. No change to the native encoding or its size limit is required for these cases.

**Integration boundary.** The original Lock scans extra bytes for recognized messages. The tested data avoids that encoding. A future automatic composer needs evidence that providing another witness preserves the intended message choice. The digest receipt also requires access to the original material at redemption. The holder should obtain and retain it before accepting the Cell.

## Fully raw custom entry · High · Verified at the development pin

Run [the two-mode replay](research/mixed-bundle/) at `c4a998a8`. The compiler's entry encoding is empty for both no-parameter readers. Developer and Architect each reproduce four signed mint and burn transactions with two raw witnesses apiece. Both modes reject all eight stale slot commitments. In the custom profile the original Lock and the Type read the same raw SighashAll without any CSARG payload. Keep this case in #144. Preserve transport without granting signing or verifier authority to a byte packer. These bundles still require an active CellScript program.

**Cost regression · Medium · Confirmed live.** The [public deployment](docs/placement-groups.json) used 10,310 and 10,326 Type cycles for custom mint and burn. The [development deployment](research/mixed-bundle/readers-groups.json) used 10,382 and 10,398. Observed stack rose from 3,504 to 4,704 bytes and touched page bytes from 16,384 to 20,480. The ELF grew eight bytes. These runs use new keys and Type hashes. The [earlier controlled comparison](docs/development-040/README.md) also found the stack increase. Keep exact deployment checks and trace frame allocation before attributing the cost to one backend change.

## Entry placement collision · High · Interoperability

At `1f465296` run `./scripts/check.sh` and inspect [the signed collision](docs/ENTRY_MODES.md#where-sharing-fails). The Co-Build raw seal and the native Type both select witness 0. A signed entry payload at 1 leaves the Type rejecting with 25. The preflight reproduces the incompatibility without signing. The compiler obeys its declared wrapper ABI. Request a Recipe diagnostic naming the conflicting positions and consumers, plus explicit alternative placement only where the scripts authorize it. The pinned example uses a separate Type and an exact first-extra reader. Track [#144](https://github.com/CellScript-Labs/CellScript/issues/144).

## Shared input ordering and spendability · High · Recipe requirement

The [mixed spend](docs/MIXED_INPUT.md) at `1f465296` commits with the standard Lock first. Both new signatures verify on the reversed inputs, yet the native Type rejects with 25. Run `./scripts/node.sh --mixed`. Resolve the first group input from the planned OutPoints before signing, and check whether the proposed output has an authorized future spend under the protocol. Reordering requires a new authorization review. A second participant or input may be unavailable. The signed extra matches the typed request by host check only. Express the two signer views independently and declare any on-chain equality obligation. Track #144 and #145 in CellScript.

**Confirmed on two deployments at `1f465296`.** The [independent redemption test](docs/MIXED_INPUT.md#can-each-owner-spend-alone)
spends each issued receipt as the only input in a signed dry run. The 478-byte
standard case passes. The 535-byte Co-Build case fails at `Inputs[0].Type`
with exit 25 despite a verified signature covering a correctly addressed
table in the extra. The 851-byte joint spend commits. Both saved deployments
run in `./scripts/check.sh`. The research builder checks both future slot
assignments before signing the mint. For applications promising independent
redemption, require this check before issuing the Cell. An incompatible
Lock and Type need a different placement contract chosen before deployment.
There is no automatic Recipe guarantee of future spendability.

## Physical entry claims · Medium · Follow-up on #144

With development compiler `c4a998a8`, run [the mixed bundle study](research/mixed-bundle/README.md). Both modes preserve all 886 and 851 bytes. The reversed case reports `witness 0 mixes raw and WitnessArgs claims` when the harness derives and supplies the required entry index. Expose the resolved entry owner, source and conflicting Lock in a structured diagnostic. Retain preflight for future spendability and explicit checks of external signers. This observation concerns diagnostic scope. It does not establish a compiler miscompilation.

## Small native payload uses more stack · Medium · Cost investigation

Same compiler and command. [Two deployments](docs/ENTRY_MODES.md#evidence-and-limits) give 6,800 observed stack bytes for the 44-byte native payload, 2,864 for the explicit extra reader and 1,808 for Rust. The native wrapper has a 4,096-byte decode buffer. Measure bounded decoding separately before attributing the difference to the buffer. Preserve full envelope validation, group selection and rejection behavior when reducing the reservation.

## Wrapper reads and signing coverage · High · Integration requirement

At the same pin, compare the generated `native.elf.meta.json` and `extra.elf.meta.json` under `target/artifacts`. The native body has five context reads and two witness parameters. The explicit reader has seven context reads, including the witness access. Both require signed action bytes. Derive signer coverage from the entry placement and the body together. The [harness](src/main.rs) checks both metadata sources. No incorrect checker acceptance is claimed. Track [#145](https://github.com/CellScript-Labs/CellScript/issues/145).

## Evidence boundary · High · Open

Run `./scripts/check.sh` for the [25 paired Type examples](docs/messages.json) and [9 projected action examples](docs/measurements.json). The [signed replay](docs/SIGNED_NODE.md) now exercises the original Lock demos, OTX and both Type implementations. Independent Lock translations and both ProtocolBundle assurance modes remain open.

Track these as integration gaps. No compiler defect is inferred from an unfinished protocol. Resolve them with generic role and witness bindings and compare against actual reference executions. Record each compiler change separately from the protocol revision.

## Schema revision identity · High · Interoperability

The [issue candidate](docs/SCHEMA_ISSUE.md) documents the two SighashAll layouts, reference exits, paired tests and a generic composition check. No upstream issue has been filed.

## Native library feature selection · High · Open

**Compiler** [1f465296](https://github.com/CellScript-Labs/CellScript/commit/1f465296582894c0269e890a6fd05c8f9fc1e1b8), package 0.33.0-alpha.2, Rust 1.97.1, Linux x86-64.

A downstream Rust consumer enabling only `vm-runner` with default features disabled fails before compiling the protocol. An isolated empty consumer reproduced 246 compiler errors, including missing imports of base64, clap and colored. The expected outcome is either a working native library or one precise unsupported-feature diagnostic. This repository enables `cli` and `vm-runner` explicitly. CLI integration is a build dependency even when the consumer only needs compilation and VM execution.

See the [unfiled issue candidate and minimal reproducer](https://github.com/CellScript-Labs/cellscript-ickb/blob/main/docs/ISSUE_NATIVE_FEATURES.md). Test the supported library feature combinations in isolation and gate CLI-only imports consistently. The same build configuration is used by all ten initial projects.

### Compiler follow-up · 2026-12-12

The failure remains reproducible on this repository's compiler pin. Local compiler change `af72b53ec` separates the CLI from the native library and adds a standalone VM feature check. A separate Rust consumer with default features disabled compiled with `vm-runner` alone and could reference the compiled ProtocolBundle checker. The native feature matrix and the host build of the WASM feature passed. Recheck at a published revision before retiring the compatibility entry.

## Personalized transaction reads · #145 · Partial implementation

At [99f05c375](https://github.com/CellScript-Labs/CellScript/commit/99f05c3753516c0dd2d7020bfcc36b8b8d6aa1b6), run [the native replay](research/signing-transcript/). All 98 historical digests and 54 controls match the host reference, generated TypeScript and guest operation. The signed receipt additionally binds an 8,193-byte extra to the Cell data. Legacy input resolution remains on the host in the digest probes. The high-priority gap for complete legacy signing remains open.

**Medium · Explicit default domain cost.** In [the matched controls](research/signing-transcript/measurements.json), compare transaction gather to the personalized call with the literal default domain under the same compiler. Across the 62 comparable cases, the expected zero extra cycles and bytes become 995 additional transaction cycles and 1,112 extra ELF bytes each. Preserve the existing default helper. Consider specializing proven immutable domains while retaining typed descriptor identity, ordered failures and independent verification. Short and zero-padded domain declarations require distinct descriptors even when their digests match.

**Medium · Standalone builder source discovery.** At the same revision, place the one-file probe above an extracted compiler checkout in the same directory and run the generated builder command from [the harness](research/signing-transcript/replay.rs). It encounters an unrelated negative syntax seed under the extracted tree. A dedicated source directory resolves this. Document discovery scope when generating single-source builders.

## Signing domains · High for Lock migration · Open

At compiler 1f465296, use the [minimal example and three vectors](docs/ISSUE_SIGNING_DOMAINS.md) with Rust 1.97.1. Two independent BLAKE2b implementations agree on all three digests. The ordinary zero-lock helper has a different preimage and length encoding. A digest built with a byte prefix instead of the BLAKE2b personalization parameter differs in every case. A generic bounded hash operation with explicit domain and ordered resolved input reads would let authors keep this logic in source and preserve auditable evidence. This is an expressiveness request. No compiler miscompilation was observed.

## Node integration · Evidence update

The [archive replay](node/src/receipts.rs) uses ckb-testtool 1.1.1, ckb-vm 0.24.14, ckb-script 1.1.0 and ckb-verification 1.1.0. During initial dependency resolution, ckb-verification 1.2.1 referred to `TransactionError::DaoOutputDataMismatch` absent from the selected ckb-types 1.1.1. The host test now uses the matching locked package set. Preserve [node/Cargo.lock](node/Cargo.lock) and use `--locked`. This host dependency issue is separate from CellScript semantics.

An initial host encoder treated OtxStart as a fixed struct. The node returned 7. Encoding the four offsets as the [declared Molecule table](https://github.com/cryptape/ckb-transaction-cobuild-poc/blob/e29514f9b1206b40f2bbc7b97e86c6f35373b0b0/schemas/basic.mol) fixed that test. No compiler or verifier changes were needed.

## Message Type compiler comparison · Medium · 2026-12-12

[Reproduction, measurements and replay files](docs/development-040/README.md) cover 25 paired cases. Expected stable verdicts and bounded resource costs on identical sources. Compared with `1f465296`, both local development builds `3ebcd53b` and `5ee88b677` preserved every exit but changed the program and its costs. The two development executables match each other byte for byte. Peak observed stack displacement grew by 1,200 bytes. The maximum touched page count grew by one 4 KiB page. Compare live buffers and stack allocation across message layouts before adopting the new build. The public fixtures remain pinned. Their exact cost snapshots reject the development output.

## Witness layout and signing coverage · Integration review

With compiler `1f465296` and the [pinned reference](upstream.rev) run `cargo test --locked --test witness` after preparing the project. The [inventory](docs/witness.json) covers 10 application transactions and 30 slots, including 10 extras. The paired layouts, Lock and Type group positions and archived fingerprints pass. The branch-specific [witness policy](docs/WITNESS.md) lists signing and trust boundaries. The tests concern this corpus. Generic read coverage, conflicting writers and the signing order for new combinations still need review. Record any divergence with the exact upstream payload, reader, signing transcript and independent replay before assigning a compiler regression.

## Raw witness slots in ProtocolBundle · High for composition · 2026-12-12

The [joint Spore study](docs/JOINT.md) reproduced a documented SDK limitation on compiler `1f465296`. The two Types and original Locks accept all twelve transactions in each of two runs on CKB 0.207.0. The adapter expects canonical `WitnessArgs` everywhere. All 40 slots in each run fail that decoder, including four empty continuations. Expect an explicitly declared protocol encoding to retain its exact ordered bytes and signer coverage. Run `./scripts/joint.sh --saved` for the [minimal reproduction for #144](docs/ISSUE_RAW_WITNESSES.md). The host builder can construct this study. SDK admission and Recipe verification are open. No existing verification rule was relaxed.

The first measurement attempt expected two VMs per Lock. The original Lock dynamically links auth in one VM. The corrected observer requires one image per group and reconciles all group cycles with the node. This was an assumption in the experiment.

## Signing transcript identity · High for composition · 2026-12-13

The [#145 regression](docs/ISSUE_SIGNING_DOMAINS.md#parameter-aliases-and-chunk-boundaries) runs on the public compiler pin with no new dependency. It covers nine distinct effective domains. Four shorter byte names also admit a trailing-zero spelling with the same effective parameter. Stream boundaries alone carry no field framing. Compare the actual parameter bytes and complete ordered encoding when composing signer requests. Enforce coverage separately from who owns each range.

[CellScript #144](https://github.com/CellScript-Labs/CellScript/issues/144) tracks ownership and ordering. The [follow-up](docs/ISSUE_RAW_WITNESSES.md#frozen-transport-follow-up) demonstrates lossless frozen bytes on the development compiler. The 100 sealed ranges across all protocols still need a checked signing path before any authorized edit.

## Reusing signing digests across groups · High for SDK design · 2026-12-13

The [cross-project regression](docs/SIGNING_COVERAGE.md) on receipts from compiler `1f465296` reconstructs 108 signing messages in 126 Lock groups. Nine transactions require different signers for the same digest. Two Fiber revocations share a message despite different transaction and Lock hashes. The Co-Build mint controls exhibit the other direction, with three digests per raw body. Use the documented `compare_ten_projects` test to reproduce. A transaction hash alone cannot select the transcript. A digest alone cannot select an authorized signer. These are constraints on [#145](https://github.com/CellScript-Labs/CellScript/issues/145), with no finding of incorrect signature reuse by an existing wallet.

Keep the ordered witness vector, the exact codec, the signer and the designated edit range bound to each signing request. In the 24 MessageAll groups, replacing a present empty output type with an absent one changes every signing digest. Preserve both encodings through [#144](https://github.com/CellScript-Labs/CellScript/issues/144). An excluded field still needs an owner and final verification.

## Witness roles can change during OTX extension · High for signing · 2026-12-13

The [new staged test](docs/OTX_EXTENSION.md) uses the public compiler pin and original OTX Lock. In four settlements, slot 1 moves from extra to input-aligned while its bytes, OTX ordinal, signing digest and seal remain unchanged. The transaction grows from 578 to 929 bytes. An obsolete first-extra selector would read slot 2. Re-resolve logical selectors for every new candidate. Retain a previous authorization only after its exact coverage and policy are rechecked. The current frozen profile can still transport a completed vector. An application may use an external signing process with explicit verification. This result requires no general-purpose scheduling language or automatic approval of transaction extensions.

## Helper frame growth · Medium · Local compiler fix under evaluation

Run [the four-build comparison](research/function-frames/) on `src/message.cell`. The selected-entry inlining cap at `c67b144da` separated `classify`. Peak stack rose from 3,504 to 4,704 bytes, with 217,620 cycles across 25 primary cases. Keep the cap for bounded frames. Reserve temporary and scratch storage only where required. Candidate `7d1388acf` reduces the peak to 2,496 and total cycles to 215,880. All observed exits, the complete control ProofPlan and the action EffectFacts remain stable. A new ELF changes deployment identity. The candidate remains a separate development experiment.

**High · Checker constraint during development.** An initial attempt dropped an implicit scratch reservation used by fixed-record indexing. The independent checker returned V2420 on the compiler's zero-cost abstraction test. The candidate retains that reservation even on the local copy path. Repeat the compiler's `zero_cost_abstractions` and `stack_layout` suites before integration. Preserve the checker rule and compare per-case costs on further compiler revisions.

## Policy helper admission · Medium · 6e4438686

After the [shared-slot replay](research/mixed-bundle/policy/README.md), run [helpers.sh](research/mixed-bundle/policy/helpers.sh). Calling the original stream helper from two policy actions returns E2101 for an operation outside the bounded caller-value policy body. Moving the witness count guard into each action admits the rest of the helper with independent checking at 13,424 ELF bytes. The signed inline version is 13,296 bytes. A small private function that performs only the count comparison also compiles at 13,296 bytes. The diagnostic identifies the callee without the rejected operation or its span. Identify the unsupported lowered operation and its source before considering any change to the checked instruction set. The probes establish compilation behavior only.

## Same positional layout under changed meaning · High for client integration · 6e4438686

Run [the identity comparison](research/mixed-bundle/policy/identity.mjs) after building both SDKs. For the same number and group keys, a byte count and a last-byte index give the same CSPOL payload with the same action tags. All four reviewed identity hashes change. The application rejects a mismatch on any one field before encoding. Retain explicit interface, typed semantics, runtime ABI and deployment checks across upgrades. This is a client obligation demonstrated on a candidate build. No incorrect Checker admission was observed.

## E2101 retest · Fixed admission at b52e7e278 · Medium residual cost

Run [the retained helper replay](research/mixed-bundle/policy/retained/). The policy transaction read list omitted `CkbWitnessCount`. The correction admits the retained function and preserves the inline deployment bytes. Both helper placements reproduce mint, single-holder rotation and burn with all five negative controls. Sharing the count saves 40 ELF bytes and eight cycles per Type group against duplicating it. The retained function still costs 256 stack bytes, 88 ELF bytes and 62–78 cycles per Type group over inline code. Track frame allocation and call overhead separately from the corrected admission rule. Keep precise operation diagnostics for other unsupported calls open.

## Guard order under missing material · Medium for diagnostics · 731a4af52

Run the [retained helper replay](research/mixed-bundle/policy/retained/#simultaneous-failures-on-a-signed-rotation). On the same raw rotation, sign a single entry witness with no material. Repeat with either CSPOL record removed. Expect every proposal to fail and the verifier to report the first failing group. All nine dry runs reject. All 18 isolated Type exits agree with source order and dispatch. An absent action key gives 25. A count assertion gives 5, while a size query before the count gives 1. Changing the script hash can also change which Type reports first.

This is an observable source-level distinction. The experiment found no optimizer reordering. Keep the caller's guard order when extracting shared helpers if an application depends on its rejection numbers. Test per-group and transaction results separately. No encoding change is indicated.

## Loop-built transcript inputs · High · 94d1d21b4

The [ten-line reproducer](research/signing-stages/dynamic-prefix.cell) constructs a prefix by appending 32 bytes before calling the native personalized hash. Place it in the [approval package](research/signing-stages/approval/) in a scratch directory, remove the unused external verifier section, then run `cellc lock` and `cellc build --entry-action verify --frozen --artifact-assurance independent`. Expected a checked 32-byte prefix. Observed E2400 / V2420, a write without private stack provenance at 0x103f0. The [signed experiment](research/signing-stages/) initially encountered the same diagnostic at 0x10cc4 when it constructed the verifier payload inside the function that also computed the digest.

The archived implementation isolates the digest in a private helper. The checker remains enabled. Emit guarded stack stores with an independently recognizable lower and upper bound for every scalar width. Test exact capacity and the first excess element with optimizations on and off. Keep original deployment identities and receipts when retesting.

**Retest at 071337a02.** The compiler now bounds scalar vector writes at the write address after control-flow joins. All 21 structured vector tests pass. The [CPC Type](research/signing-stages/cpc/src/main.cell) constructs its prefix and external verifier payloads in loops with independent checking. Both deployments completed all five steps.

## Wallet review · High · Corrected for packed reads at 871f2c9e5

At 2cb110a2f a generated builder could compute a digest but offered no ordered coverage review or canonical descriptor hash. A short domain and a zero-padded domain can have identical digests. A wallet needs to distinguish the two requests. Run `./research/signing-transcript/replay.sh --review` and `./research/signing-stages/replay.sh --cpc`. The generated review agrees with Rust on 152 digest cases and ten signed CPC steps. It reports the complement of direct packed reads. Prefix and suffix provenance, the active policy, signer rights and deployment identity still require separate checks. Bind those inputs to the prepared transaction before requesting a signature.

## Default-domain follow-up · Medium · 202614e86

The [matched experiment](research/signing-transcript/#default-domain-specialization) now meets its four guest budgets on all 62 cases. Run `./research/signing-transcript/replay.sh --optimized` to check the earlier report, same-source comparisons and direct gather controls. A one-use literal before the call permits the compiler to remove its temporary vector. The fixed gather exposes its domain to the wallet and rejects a different one. Keep shared or mutable inputs on the dynamic path unless their value, lifetime and failure order can be proved.

## Explicit default domain · Medium · 871f2c9e5

Use the [matched replay](research/signing-transcript/#wallet-review-and-vm-costs-at-the-cpc-pin) with one span and an explicit constant `ckb-default-hash`. The target is the cost of the ordinary gather. All 62 pairs cost an extra 995 cycles, 369 instructions, 272 stack bytes and 1,112 ELF bytes. The syscall counts agree. Specialize only when the domain is proven constant, keeping descriptor identity, failure order and independent machine checking.

## Partial preparation extension · High integration boundary · 202614e86

Run `./research/signing-stages/replay.sh --cpc`. Changing the last reservation in a [four-approval rotation](research/signing-stages/cpc/#partial-rotation-extension) leaves the policy digest unchanged. Blindly importing the earlier responses must fail. The SDK rejects direct import, rechecks the first three authorizations under explicit application permission and requires a new fourth request. The wallet waits for the completed witness. The application still owns the precise list of permitted edits. These results cover witness layout and leave broader transaction extensions open.

## CPC authority · High integration boundary · 871f2c9e5

[Rotate both keys](research/signing-stages/cpc/) and try an approval from the previous revision. The Type rejects the replay with 48. The host plan also rejects a different live input or verifier before signing. This relies on the application decoding state, authenticating the deployment and authorizing the single direction of migration. A digest descriptor alone cannot establish these facts. Keep the checked state and verifier contract available to offline reviewers. The measured profile has one input, fixed-width ECDSA and Schnorr proofs and one successor. Multiple policies, variable-length post-quantum proofs and other migration rules need independent evidence.

## Signing after a resized seal · High · Reproduced at 871f2c9e5 and addressed at a5c6ac439

Reserve one byte per policy proof for a four-party [joint rotation](research/signing-stages/cpc/#what-happens-when-a-seal-changes-size). The wallet must commit to the final 342-byte extra, including the 322-byte lock. The original planner required a 322-byte reservation. Its general signing session rejected any witness read when a seal could resize. The new planner takes explicit reservations. A logical framed witness read resolves the serialized position and current length only after the required writers finish. The response includes the exact packed transcript. A changed coordinate requires renewed approval even if the message hash happens to match.

Run `./research/signing-stages/replay.sh --cpc`. The [new signed examples](research/signing-stages/cpc/#compact-and-full-width-preparations) compare two reservations and both assurance modes per transaction. Every preparation produces the same final bytes for its transaction. This profile has one length-framed extra. Interleaved framing, direct messages and variable-width verifier formats still need separate coverage.

### Resolved signer review and relocation (P2)

The [mixed replay](research/resolved-coverage/README.md) at 9821163c6
reproduces five independently recovered digests with exact resolved
inputs. Running it from a second temporary directory changed both
materialization hashes and their derived review bindings. Only
`source_units[0].path` and `source_hash` changed in the native metadata.
An archive should distinguish reproducible semantic coverage from the
specific checkout used for admission. Recompute and validate the full local
binding on each run. A future portable provenance representation should
retain owner and content checks before claiming cross-checkout equality.

### Paired ranges and reproducible builds (P2)

At d99d9bfed a private span literal retained two extra load cycles per
one-span transaction compared with explicit columns. The compiler now
initializes each private column at its first push. The [152-case replay](research/paired-spans/README.md)
at 0669ae95e removes the excess and reproduces the 62 fixed-domain ELF
files exactly. A first reproduction shared a Cargo target between two
Git archives of the same package version. Cargo rebuilt the harness
without rebuilding the changed compiler library. The driver now isolates
each compiler revision and compares the entire raw report, including
the executable digest. The [signed CPC runs](research/paired-spans/cpc/README.md)
retain the earlier first failures and parent stack size. A compiler
change still requires a new deployment identity.

### Structural identity of witness frames (P1)

The prior session let the first length word become part of an opaque
prefix. A second length after a witness was inexpressible. A wallet
reviewer should see the frame next to the selected witness. The
[session replay](research/session-v3/README.md) at db1f3b86c checks
the wallet transcript in both generated SDKs and refuses an omitted
frame. Every historical signed byte and measured cycle count reproduced
for this pair of deployments. Existing senders must prepare a new plan.
The session format change leaves the deployed CPC format unchanged.

## CPC provenance on compiler 48f9aa41b

Using a new compiler identity with the original session receipts failed
the revision check even though the ELF matched. The [dual-mode study](research/dual-sdk/)
keeps the original records intact and uses two fresh deployments to bind
the new compiler, generated builders and signing requests. Both runs
preserve the parent stack peak and the same rejection positions.

### An unchanged segment digest can conceal a replaced seal (P1)

At 4393f6868 the read-only coverage checker could reconstruct the
ordinary Co-Build messages. It had no counted-range or signed-prefix
operation. The [two-signer reproduction](research/segment-coverage/)
retains a 181-byte witness at absolute slot 1 when the second input
arrives. Change only the recovery byte, or change the encoded count
while retaining the old selection. Digest equality alone accepts either
change. The application requires the identical witness.

At 836d0300d the checker compares the full prefix and observations and
rejects both changes on both arms. All 20 signer records match the
protocol reconstruction. Validate the layout and participant rights
before selecting ranges, then verify each final seal. A new suffix
needs its own authorization.

## CPC proof construction · 6b5848227

The [paired experiment](research/compact-cpc/) replaces two byte-at-a-time
proof loops with a shared helper using the existing exact 32-byte witness
reader. Each step saves cycles with the same message, signers and final
wire bytes in the synthetic comparison. Larger transfers add 16 to 58
synchronous syscall cycles. A trial with a fieldless algorithm enum used
32 extra bytes of stack on initialization. The accepted named u8 constants
and explicit selector check avoid that increase. The typed constant
declaration uses a literal. An explicit cast in that initializer reached
a lowering error at the use site on this compiler. Diagnose the excluded
expression at the declaration.

## Independent variable-length CPC approvals · High · b833c00f7

With the [previous driver](research/compact-cpc)
at compiler 6b5848227, one policy member could declare only a fixed
seal width. A single hard-coded offset cannot cover incumbent and
successor ECDSA responses of different lengths within the same rotation.
The generic session already supported resizing. The CPC decoder and
writer contract needed explicit framing to establish each boundary.

The [new experiment](research/framed-cpc) uses
[the updated adapter](https://github.com/CellScript-Labs/CellScript/commit/b833c00f7339d0f7695348da051abe2381203d3e).
Run its replay to check a 407-byte payload with two independent length
prefixes and two fixed approvals. Editing only the second length fails
with 47. A properly framed but truncated DER proof fails with 48.
Both deployments committed all five transitions. A changed encoding
requires a new verifier binding, a new policy deployment and fresh signing
requests. The two verifiers have different contracts and execution costs.

## P2 · Resolved Lock review in a generated wallet

At CellScript `b833c00f7`, generate a TypeScript builder and try to
reconstruct a signing digest from a packed transaction and its resolved
inputs for Co-Build and mixed Lock groups. The packed-span API lacks previous outputs
and the external Lock's witness normalization. Applications had to
duplicate the update order to reproduce the reference digest.

At `758b09883`, run the [wallet replay](research/wallet-coverage/).
The generated `reviewResolvedLockMessage` accepts authenticated input
records and an explicit profile. Five complete Rust traces and twenty segment records matched. Sixty changes to signer, OutPoint or personalization were detected in each mode.
Keep the independent Rust comparisons when changing serialization or
normalization. Wallets still own the trust decision for resolved cells.

## Bind request kind alongside the complete CPC operation

**High, checked at [e4e1b0984](research/typed-cpc/compiler.rev).** Under
the former single-variant builder, applications indexed packed operands
directly. Once a raw operation can coexist with a gather, the operation
index alone does not identify the policy message. The [pinned replay](research/typed-cpc/)
requires a packed operation at the expected helper and rejects missing
tags and a complete raw replacement. Ten transitions succeeded and
44 controls failed on two new development chains. Regenerate the
manifest with the compiler and verify the full operation before signing.

## Confirm the next verifier before dispatch

**High, measured at [4b653752c](research/preflight-cpc/compiler.rev).**
In a four-approval rotation every member signs the same digest. Matching
that digest alone would miss an incorrect verifier or swapped owner.
The [two trials](research/preflight-cpc/) checked all 152 requests against
the deployed policy in CKB-VM before signing. Repeating the prefix for
each owner costs over 38 million local Type cycles per full rotation
including the wallet check. That cost and the required order are specific
to this diagnostic. Retain independent final execution. A general SDK
needs an authenticated way to select a branch before dispatch and
recheck its assumptions after the real proof changes the witness.

## Recheck the signed witness after wallet dispatch

**High.** At [4b653752c](research/preflight-cpc/compiler.rev) the
application constructed the probe and wallet message. Repeat a
four-member rotation with a compact initial reservation, restore the
approvals and apply the wallet signature. The policy digest stays the
same while the packed transaction changes. Reusing the wallet probe as
the final observation would miss this change.

At [8774afd8b](research/checked-dispatch/compiler.rev) the adapter builds
the probe and the standard wallet transcript. It rejects the earlier
transaction hash at signed review. The [two trials](research/checked-dispatch/)
checked 152 dispatches and matched all 44 signed reviews to the final
Type executions. Retain separate final authorization and authenticate
the loaded programs in the observer. This result covers the single-Cell
unanimous policy. Other policies need their own executable evidence for
branch selection.

## Resolved in a423151b0 · Bind the wallet request to its observed Lock group

Previously the CPC driver hand-assembled the wallet transcript. A packed
descriptor could describe the same bytes without identifying the live
Lock group. This was a high priority source of duplicated wallet logic.
Run the [session v5 comparison](research/resolved-wallet/). The adapter
now reconstructs the group from the materialized inputs, rejects changed
observations and rechecks the final Type proofs. Both generated SDKs
reproduced all ten wallet scopes. Keep the actual Type execution checks
because digest equality alone cannot identify the executed caller.

## High · A valid segment signature can survive a change in witness position semantics

At 5db2233b4 reproduce the [ordered exchange](research/segment-approval/).
Extend the single signed order with a second input, output and signer.
Witness 1 becomes input-aligned. Requiring an identical descriptor loses a
valid first signature. Checking just the digest accepts a replaced seal or
count under an unchanged selection. The generated SDK now compares the
original and extended transactions, including all omitted bytes of the
prefix. Both modes match the independent checker before and after the
second signature. Keep the external wire checks and actual signature
verification at the application boundary.

## High · Review the new CPC write before importing a partial approval

At [a423151b0](research/resolved-wallet/compiler.rev) the application
[checked the approved edit during import](research/signing-stages/src/cpc/extension.rs).
It had to derive the set of affected signers itself. Replace the last
one-byte reservation with 96 bytes while keeping the Type digest fixed.
A digest comparison alone cannot distinguish the two requests. In this
fixture the deterministic proof also has the same bytes.

[34bb03f4a](research/extension-review/compiler.rev) adds an explicit review
and requires a dependency-closed selection. The [paired experiment](research/extension-review/)
keeps the first three approvals, rejects the stale fourth response and
requires the wallet to wait. The general import now checks artifact
assurance as well as chain identity. Keep the application check of the
full authorized edit. A valid preview alone cannot authorize a change in
the policy or the business transaction.

## High · Rebuild the policy behind a wallet request

The [explicit Lock study](research/explicit-fields/) used the Rust adapter
to derive approvals. The previous generated wallet could reproduce a
digest without deriving the required key changes or the rotation context.
A wrong network can preserve the raw CPC message while changing the
session. A wallet needs both commitments to review a proposal.

At [8c3d4cfb0](research/policy-sdk/compiler.rev) the [review](research/policy-sdk/review.mjs)
reconstructs the spent Cell and decodes the predecessor and successor.
Run the [two-deployment comparison](research/policy-sdk/). Alter the
network anchor, remove the handover rule, then swap a retained verifier.
The network change preserves the digest and changes the context. The
other two changes reject. Each assurance mode matched ten signed Rust
sessions and rejected 128 invalid inputs. Keep the trusted decoder,
verifier admission and independent authorization in the wallet. A
well-formed policy message alone cannot approve a change.

## High · Check returned proofs before asking the Lock owner to sign

The [transition reader](research/policy-sdk/) at 8c3d4cfb0 recovered the
members and their messages. The wallet still had to store the association
between a request and its reply, encode variable proofs, resize both
Molecule tables and derive a new Lock digest. In the rotation, enlarging
the fourth reservation changes every request ID while preserving the
members' message. Trusting the message alone loses the proposal binding.

At [ec56887a5](research/wallet-signing/compiler.rev), run the
[wallet trial](research/wallet-signing/) in both assurance modes. Restart
the caller after each dispatch. Submit the original IDs in the enlarged
proposal, then corrupt each proof separately. Both checks must fail.
The host can transfer three valid proofs only after the Rust extension
check and explicit reassociation with fresh requests. The fourth member
and the Lock owner sign in that order. A wallet must still authenticate
the spent Cell, authorize the transition and implement proof verification.

## Resolved for the unanimous profile · Resizing the approval witness

With [ec56887a5](https://github.com/CellScript-Labs/cellscript-cobuild/blob/f29ecb764e20e874ad568dabab4004b1b727fe00/research/wallet-signing/wallet.mjs)
the wallet rewrote three response associations after Rust approved a
change to the fourth reservation. This duplicated an authorization
decision in application code. An unchanged digest can hide a moved seal.

With [f25049d76](research/wallet-signing/compiler.rev), run the
[wallet replay](research/wallet-signing/). Both SDKs matched the Rust
commitments, including a no-transfer decision, in two deployments.
The wallet now supplies an explicit set of writers and consumes the
verified responses returned by the SDK. The policy ELF remained
byte-identical. This change covers zero reservations in a dedicated
approval witness. A different protocol needs its own authorization rules.
