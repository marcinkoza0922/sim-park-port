use super::{END_MARKER, ResourceType};

/// A group being built: type, ID and entries (`None` = empty slot).
type PendingGroup = (ResourceType, u32, Vec<Option<Vec<u8>>>);

/// Writes `.SPD` archives, for synthetic test data and fuzzing seeds.
#[derive(Debug, Default)]
pub struct Builder {
    groups: Vec<PendingGroup>,
}

impl Builder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a group; `None` entries become empty slots.
    pub fn group(&mut self, kind: ResourceType, id: u32, entries: Vec<Option<Vec<u8>>>) {
        self.groups.push((kind, id, entries));
    }

    /// Lays out the index, the end marker, 16 padding bytes, then the data in index order.
    ///
    /// # Panics
    /// If the archive would exceed 4 GiB.
    pub fn build(&self) -> Vec<u8> {
        let index_len: usize =
            self.groups.iter().map(|(_, _, entries)| 12 + 12 * entries.len()).sum::<usize>() + 4;
        let mut index = Vec::with_capacity(index_len);
        let mut data = Vec::new();
        let data_start = index_len + 16;
        for (kind, id, entries) in &self.groups {
            index.extend_from_slice(&kind.0.to_le_bytes());
            index.extend_from_slice(&id.to_le_bytes());
            index.extend_from_slice(&u32_of(entries.len()).to_le_bytes());
            for entry in entries {
                let (offset, size) = match entry {
                    Some(bytes) => {
                        let offset = data_start + data.len();
                        data.extend_from_slice(bytes);
                        (u32_of(offset), u32_of(bytes.len()))
                    }
                    None => (0, 0),
                };
                index.extend_from_slice(&offset.to_le_bytes());
                index.extend_from_slice(&size.to_le_bytes());
                index.extend_from_slice(&0u32.to_le_bytes());
            }
        }
        index.extend_from_slice(&END_MARKER.to_le_bytes());
        index.resize(data_start, 0);
        index.extend_from_slice(&data);
        index
    }
}

fn u32_of(n: usize) -> u32 {
    #[expect(clippy::expect_used, reason = "test-data builder; documented panic")]
    u32::try_from(n).expect("archive larger than 4 GiB")
}
