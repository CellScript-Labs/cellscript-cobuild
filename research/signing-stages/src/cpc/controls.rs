// SPDX-License-Identifier: MIT
//! Reconstruct each mutation. Preserve valid wallet coverage when testing
//! the Type, even for a different successor or a deliberately invalid seal.
use super::*;

pub(super) struct Controls<'a> {
    pub ctx: &'a Vm,
    pub ty: &'a Value,
    pub net: Option<&'a CkbDevnet>,
    pub source: &'a Source<'a>,
    pub archive: &'a mut Value,
}
impl Controls<'_> {
    fn reject(&mut self, label: &str, tx: &TransactionView, exit: i64, creation: bool) -> Result<()> {
        let wallet = exit < 0;
        let location = if wallet {
            "Inputs[0].Lock"
        } else if creation {
            "Outputs[0].Type"
        } else {
            "Inputs[0].Type"
        };
        let code = if wallet { SECP } else { self.ty["code_hash"].as_str().context("CPC hash")? };
        let candidate = if wallet {
            tx.clone()
        } else {
            let hash = message(tx, 0)?;
            let sig = match self.source {
                Source::Live(keys) => sign(hash, &keys[0]),
                Source::Saved(_) => decode_hex(self.archive["controls"][label]["wallet"].as_str().context("wallet seal")?)?,
            };
            let signer = recovered(hash, &sig)?;
            ensure!(self.archive["owners"][0] == json!(signer));
            replace(tx, 0, sig)?
        };
        let reason = self.ctx.verify_tx(&candidate, MAX).expect_err("invalid control accepted").to_string();
        ensure!(reason.contains(location) && reason.contains(&code[2..]), "{label}: {reason}");
        let actual =
            reason.split_once("error code ").context("VM exit")?.1.split_whitespace().next().context("exit")?.parse::<i64>()?;
        ensure!(actual == exit, "{label}: {reason}");
        let result = json!({"location":location,"code":code,"exit":exit,"wallet":hex0x(&lock(&candidate,0)?),
            "transaction":ckb_hash_hex(candidate.data().as_slice())});
        if let Some(net) = self.net {
            net.dry_run_rejects(&rpc(&candidate)?, label, Some(location), Some(code), Some(exit))?;
            self.archive["controls"][label] = result;
        } else {
            ensure!(self.archive["controls"][label] == result);
        }
        eprintln!("refused {label} in {location} with {exit}");
        Ok(())
    }

    // The last transition uses the rotated hybrid pair. Have both current
    // keys sign each invalid request so a policy rule must reject it.
    fn successor(&mut self, tx: &TransactionView, label: &str, data: Vec<u8>, exit: i64) -> Result<()> {
        let updated = tx.as_advanced_builder().set_outputs_data(vec![Bytes::from(data).pack()]).build();
        let hash = digest(&updated, &script(self.ty)?);
        let seals = match self.source {
            Source::Live(keys) => [proof(0, hash, &keys[3])?, proof(7, hash, &keys[4])?].concat(),
            Source::Saved(_) => decode_hex(self.archive["approvals"][label].as_str().context("saved approvals")?)?,
        };
        ensure!(seals.len() == 161);
        let prev = decode(&tx.outputs_data().get(0).unwrap().raw_data())?;
        check(&prev.members[0], hash, &seals[..65])?;
        check(&prev.members[1], hash, &seals[65..])?;
        self.archive["approvals"][label] = json!(hex0x(&seals));
        self.reject(label, &replace(&updated, 1, seals)?, exit, false)
    }

    pub fn run(&mut self, signed: &TransactionView, parent: &Value, step: usize) -> Result<()> {
        let bytes = lock(signed, 1)?;
        match step {
            0 => {
                self.reject("missing initial proof", &replace(signed, 1, vec![0; 65])?, 48, true)?;
            }
            1 => {
                self.reject("missing outgoing algorithm", &replace(signed, 1, bytes[65..].to_vec())?, 47, false)?;
                let mut bad = bytes.to_vec();
                bad[65..].fill(0);
                self.reject("missing incoming algorithm", &replace(signed, 1, bad)?, 48, false)?;
            }
            2 => {
                let mut bad = bytes.to_vec();
                bad[..96].fill(0);
                self.reject("missing incumbent Schnorr", &replace(signed, 1, bad)?, 48, false)?;
            }
            3 => {
                for (label, range) in
                    [("old ECDSA", 0..65), ("old Schnorr", 65..161), ("new ECDSA", 161..226), ("new Schnorr", 226..322)]
                {
                    let mut bad = bytes.to_vec();
                    bad[range].fill(0);
                    self.reject(label, &replace(signed, 1, bad)?, 48, false)?;
                }
                let mut bad = bytes.to_vec();
                bad.rotate_left(161);
                let swapped = replace(signed, 1, bad)?;
                self.reject("stale wallet", &swapped, -31, false)?;
                self.reject("swapped authorities", &swapped, 48, false)?;
            }
            4 => {
                let prior = view(&parent["tx"])?;
                let replay = lock(&prior, 1)?[161..].to_vec();
                let policy = decode(&signed.outputs_data().get(0).unwrap().raw_data())?;
                let old = digest(&prior, &script(self.ty)?);
                check(&policy.members[0], old, &replay[..65])?;
                check(&policy.members[1], old, &replay[65..])?;
                ensure!(old != digest(signed, &script(self.ty)?));
                self.reject("replayed proofs", &replace(signed, 1, replay)?, 48, false)?;
                let data = signed.outputs_data().get(0).unwrap().raw_data();
                for (label, offset, value, exit) in [
                    ("unsupported version", 0, 2u64, 43),
                    ("stale revision", 8, 3, 44),
                    ("skipped revision", 8, 5, 44),
                    ("algorithm downgrade", 16, 1, 45),
                    ("unknown algorithm", 16, 4, 43),
                ] {
                    let mut invalid = data.to_vec();
                    invalid[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
                    if offset == 16 && value == 1 {
                        invalid[56..].fill(0);
                    }
                    self.successor(signed, label, invalid, exit)?;
                }
            }
            _ => bail!("unknown CPC transition"),
        }
        Ok(())
    }
}
