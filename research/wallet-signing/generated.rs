// SPDX-License-Identifier: MIT
//! Run the generated SDK before releasing a request to the fixture's signer.
//! Only public state, messages and existing responses cross the process boundary.
use super::*;
use std::io::Write;
use std::process::{Command, Stdio};

impl Review<'_> {
    pub(super) fn wallet_stage(&self, live: &Session<'_, Review<'_>>, request: Option<&Request>, lane: &str) -> Result<()> {
        self.wallet_event(live, request, lane, None)
    }

    pub(super) fn wallet_event(
        &self, live: &Session<'_, Review<'_>>, request: Option<&Request>, lane: &str, resize: Option<Value>,
    ) -> Result<()> {
        let plan = self.plan()?;
        let first = &plan.writers[0];
        let point = self.unsigned.inputs().get(0).context("policy input")?.previous_output();
        let (output, data) = self.ctx.get_cell(&point).context("spent Cell")?;
        let mut responses = Vec::new();
        for response in live.responses() {
            let writer = response.request.writer;
            let bytes = match plan.approvals.get(writer) {
                Some(member) => member.encoding.decode(&response.seal)?,
                None => response.seal.as_slice(),
            };
            responses.push(json!({"writer":writer,"proof":hex0x(bytes)}));
        }
        let expected = if let Some(req) = request {
            json!({"writer":req.writer,"digest":hex0x(&req.message.digest()?),"descriptor":req.descriptor})
        } else {
            Value::Null
        };
        let input = json!({
            "mode":self.prep.artifact_assurance,"step":STEPS[self.step],"lane":lane,
            "policy":hex0x(&first.policy),"context":hex0x(&first.replay_context),
            "wallet":wallet(&self.owners[0]),"widths":self.placeholders,
            "unsigned":hex0x(self.unsigned.data().as_slice()),
            "spent":{"out_point":hex0x(point.as_slice()),"output":hex0x(output.as_slice()),"data":hex0x(&data)},
            "members":plan.approvals.iter().map(|m|json!({"algorithm":m.algorithm,"key":hex0x(&m.key),
                "verifier":hex0x(&m.verifier),"encoding":m.encoding})).collect::<Vec<_>>(),
            "expected":expected,"responses":responses,"resize":resize,
            "final":(request.is_none() && resize.is_none()).then(||hex0x(live.candidate().data().as_slice())),
        });
        let mut child = Command::new("node")
            .arg("--experimental-strip-types")
            .arg(std::env::var("CPC_WALLET")?)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        child.stdin.take().context("wallet input")?.write_all(&serde_json::to_vec(&input)?)?;
        let result = child.wait_with_output()?;
        ensure!(result.status.success(), "generated wallet refused the signing stage");
        let review: Value = serde_json::from_slice(&result.stdout)?;
        if resize.is_some() {
            return preflight::append("wallet-resizes.json", review);
        }
        preflight::append(
            "wallet-stages.json",
            json!({
                "step":STEPS[self.step],"lane":lane,"mode":self.prep.artifact_assurance,
                "writer":request.map(|r|r.writer),"review":review
            }),
        )
    }
}
