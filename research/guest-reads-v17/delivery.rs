// SPDX-License-Identifier: MIT
//! Match complete calls, including short reads and enumeration termination.
use super::*;
use ckb_testtool::ckb_types::core::cell::CellMeta;
use sha2::{Digest, Sha256};

pub(super) const GROUP: u64 = 0x0100_0000_0000_0001;

pub(super) fn sha(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

pub(super) struct Cursor<'a> {
    pub(super) pending: &'a [Read],
}

impl Cursor<'_> {
    // A query's source and field must agree even when another location has identical bytes.
    pub(super) fn part(
        &mut self,
        coordinates: [u64; 4],
        offset: usize,
        requested: usize,
        value: Option<&[u8]>,
    ) -> Result<Vec<u8>> {
        let (row, rest) = self.pending.split_first().context("missing guest call")?;
        ensure!([row.call, row.source, row.index, row.field] == coordinates, "guest read differs at {coordinates:?}");
        ensure!(row.offset == offset as u64 && row.requested == requested as u64);
        if let Some(bytes) = value {
            let remaining = bytes.get(offset..).context("offset past resolved bytes")?;
            ensure!(row.status == 0);
            if row.call == 2091 {
                // A3 of load_cell_data_as_code is an input content length, not an output pointer.
                ensure!(row.returned == 137840 && requested == 139264);
                ensure!(remaining.get(..row.returned as usize) == Some(row.data.as_slice()));
            } else {
                ensure!(row.returned == remaining.len() as u64);
                ensure!(row.data == remaining[..requested.min(remaining.len())]);
            }
        } else {
            ensure!(row.status == 1 && row.returned == requested as u64 && row.data.is_empty());
        }
        self.pending = rest;
        Ok(row.data.clone())
    }

    pub(super) fn load(&mut self, coordinates: [u64; 4], bytes: &[u8]) -> Result<Vec<u8>> {
        let mut result = self.part(coordinates, 0, 256, Some(bytes))?;
        if bytes.len() > 256 {
            result.extend(self.part(coordinates, 256, bytes.len() - 256, Some(bytes))?);
        }
        Ok(result)
    }

    pub(super) fn witnesses(&mut self, tx: &packed::Transaction, group: Option<&[usize]>) -> Result<Vec<Vec<u8>>> {
        let source = if group.is_some() { GROUP } else { 1 };
        let count = group.map_or(tx.witnesses().len(), <[usize]>::len);
        let mut fields = Vec::with_capacity(count);
        for i in 0..count {
            let slot = group.map_or(i, |positions| positions[i]);
            let field = tx.witnesses().get(slot).context("missing witness slot")?.raw_data();
            fields.push(self.load([2074, source, i as u64, 0], &field)?);
        }
        self.part([2074, source, count as u64, 0], 0, 256, None)?;
        Ok(fields)
    }

    pub(super) fn seal_head(&mut self, field: &[u8]) -> Result<Vec<u8>> {
        self.load([2074, GROUP, 0, 0], field)
    }

    pub(super) fn lock_hash(&mut self, inputs: &[CellMeta], i: usize) -> Result<Vec<u8>> {
        let hash = inputs[i].cell_output.lock().calc_script_hash();
        self.part([2081, 1, i as u64, 3], 0, 32, Some(hash.as_slice()))
    }

    pub(super) fn data(&mut self, input: &CellMeta, i: usize) -> Result<Vec<u8>> {
        self.load([2092, 1, i as u64, 0], input.mem_cell_data.as_deref().context("missing data")?)
    }

    pub(super) fn output(&mut self, input: &CellMeta, i: usize) -> Result<Vec<u8>> {
        self.load([2071, 1, i as u64, 0], input.cell_output.as_slice())
    }

    fn find(&mut self, deps: &[CellMeta], image: &str) -> Result<usize> {
        let index = unique_image(deps, image)?;
        for (i, dep) in deps[..=index].iter().enumerate() {
            let bytes = dep.mem_cell_data.as_deref().context("missing program")?;
            self.part([2081, 3, i as u64, 1], 0, 32, Some(&ckb_hash(bytes)))?;
        }
        Ok(index)
    }

    pub(super) fn curve(&mut self, deps: &[CellMeta]) -> Result<()> {
        let i = self.find(deps, "52d7d0a8a553038718865c68194ca467c94bb4accd78b0416f7e5f09c986f3a3")?;
        self.part([2092, 3, i as u64, 0], 0, 1048576, deps[i].mem_cell_data.as_deref())?;
        Ok(())
    }

    // This is the loader for the pinned Co-Build auth image, not a child process.
    pub(super) fn library(&mut self, deps: &[CellMeta]) -> Result<()> {
        let pos = self.find(deps, AUTH)?;
        let auth = deps[pos].mem_cell_data.as_deref().context("auth bytes")?;
        let index = pos as u64;
        ensure!(hex::encode(ckb_hash(auth)) == "9017dadb5493e6317da3bab8a1456851d45043ff701d6455a03abdabcad99e3e");
        for (offset, count) in [(0, 64), (64, 448)] {
            self.part([2092, 3, index, 0], offset, count, Some(auth))?;
        }
        self.part([2091, 3, index, 0], 0, 139264, Some(auth))?;
        for (offset, count) in [(138880, 504), (139608, 1088), (139470, 134), (704, 336)] {
            self.part([2092, 3, index, 0], offset, count, Some(auth))?;
        }
        self.curve(deps)
    }
}

pub(super) const AUTH: &str = "e61cf1f7f6cc0b7073aa95eda79a82dcbb1a13bd2ef4bc56e43978957a7ad28b";

pub(super) fn unique_image(deps: &[CellMeta], digest: &str) -> Result<usize> {
    let mut matches =
        deps.iter().enumerate().filter(|(_, dep)| dep.mem_cell_data.as_deref().is_some_and(|data| sha(data) == digest));
    let (index, _) = matches.next().context("missing pinned image")?;
    ensure!(matches.next().is_none(), "ambiguous deployment");
    Ok(index)
}
