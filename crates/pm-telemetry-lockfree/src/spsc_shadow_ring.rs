use core::sync::atomic::{AtomicU32, Ordering};

use pm_abi::{
    SPSC_RING_CAPACITY, SabControlPage, SpscEventRecord, SpscRingError, spsc_advance_seq,
    spsc_is_empty, spsc_is_full, spsc_occupancy, spsc_slot_index,
};

pub struct SpscShadowProducer<'a> {
    write_head: &'a AtomicU32,
    dropped_count: &'a AtomicU32,
    read_tail: &'a AtomicU32,
    local_head: u32,
    shadow_tail: u32,
}

impl<'a> SpscShadowProducer<'a> {
    #[must_use]
    pub fn from_control_page(page: &'a SabControlPage) -> Self {
        let head = page.spsc_producer.spsc_write_head.load(Ordering::Relaxed);
        let tail = page.spsc_consumer.spsc_read_tail.load(Ordering::Acquire);
        Self {
            write_head: &page.spsc_producer.spsc_write_head,
            dropped_count: &page.spsc_producer.spsc_dropped_count,
            read_tail: &page.spsc_consumer.spsc_read_tail,
            local_head: head,
            shadow_tail: tail,
        }
    }

    #[must_use]
    pub const fn shadow_tail(&self) -> u32 {
        self.shadow_tail
    }

    #[must_use]
    pub fn dropped_count(&self) -> u32 {
        self.dropped_count.load(Ordering::Relaxed)
    }

    #[must_use]
    pub fn try_push(
        &mut self,
        ring_slots: &mut [SpscEventRecord],
        record: SpscEventRecord,
    ) -> Result<u32, SpscRingError> {
        if ring_slots.len() < SPSC_RING_CAPACITY {
            return Err(SpscRingError::CorruptedIndices {
                write_head: self.local_head,
                read_tail: self.shadow_tail,
            });
        }

        if spsc_is_full(self.local_head, self.shadow_tail) {
            self.shadow_tail = self.read_tail.load(Ordering::Acquire);
            if spsc_is_full(self.local_head, self.shadow_tail) {
                self.dropped_count.fetch_add(1, Ordering::Relaxed);
                return Err(SpscRingError::RingFull);
            }
        }

        let slot = spsc_slot_index(self.local_head);
        ring_slots[slot] = record;
        let next_head = spsc_advance_seq(self.local_head, 1);
        self.local_head = next_head;
        self.write_head.store(next_head, Ordering::Release);
        Ok(next_head)
    }
}

pub struct SpscShadowConsumer<'a> {
    write_head: &'a AtomicU32,
    read_tail: &'a AtomicU32,
    local_tail: u32,
    shadow_head: u32,
}

impl<'a> SpscShadowConsumer<'a> {
    #[must_use]
    pub fn from_control_page(page: &'a SabControlPage) -> Self {
        let tail = page.spsc_consumer.spsc_read_tail.load(Ordering::Relaxed);
        let head = page.spsc_producer.spsc_write_head.load(Ordering::Acquire);
        Self {
            write_head: &page.spsc_producer.spsc_write_head,
            read_tail: &page.spsc_consumer.spsc_read_tail,
            local_tail: tail,
            shadow_head: head,
        }
    }

    #[must_use]
    pub const fn shadow_head(&self) -> u32 {
        self.shadow_head
    }

    #[must_use]
    pub fn try_pop(
        &mut self,
        ring_slots: &[SpscEventRecord],
    ) -> Result<SpscEventRecord, SpscRingError> {
        if ring_slots.len() < SPSC_RING_CAPACITY {
            return Err(SpscRingError::CorruptedIndices {
                write_head: self.shadow_head,
                read_tail: self.local_tail,
            });
        }

        if spsc_is_empty(self.shadow_head, self.local_tail) {
            self.shadow_head = self.write_head.load(Ordering::Acquire);
            if spsc_is_empty(self.shadow_head, self.local_tail) {
                return Err(SpscRingError::RingEmpty);
            }
        }
        let _ = spsc_occupancy(self.shadow_head, self.local_tail)?;

        let slot = spsc_slot_index(self.local_tail);
        let rec = ring_slots[slot];
        let next_tail = spsc_advance_seq(self.local_tail, 1);
        self.local_tail = next_tail;
        self.read_tail.store(next_tail, Ordering::Release);
        Ok(rec)
    }

    #[must_use]
    pub fn drain_batch(
        &mut self,
        ring_slots: &[SpscEventRecord],
        out: &mut [SpscEventRecord],
    ) -> usize {
        let mut count = 0usize;
        while count < out.len() {
            match self.try_pop(ring_slots) {
                Ok(rec) => {
                    out[count] = rec;
                    count += 1;
                }
                Err(_) => break,
            }
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pm_abi::{EventSeverity, SpscEventKind, WorkerRole};

    #[test]
    fn spsc_shadow_ring_preserves_fifo_and_counts_drops_when_full() {
        let ctrl = SabControlPage::new_initialized();
        let mut storage = [SpscEventRecord::zeroed(); SPSC_RING_CAPACITY];
        let mut prod = SpscShadowProducer::from_control_page(&ctrl);
        let mut cons = SpscShadowConsumer::from_control_page(&ctrl);

        for seq in 0..(SPSC_RING_CAPACITY as u64) {
            let rec = SpscEventRecord::new(
                SpscEventKind::ComputeTileComplete,
                0,
                WorkerRole::Compute,
                EventSeverity::Info,
                seq * 10,
                seq,
                seq ^ 0xFF,
            );
            assert!(prod.try_push(&mut storage, rec).is_ok());
        }

        assert_eq!(
            prod.try_push(&mut storage, SpscEventRecord::zeroed()),
            Err(SpscRingError::RingFull)
        );
        assert_eq!(prod.dropped_count(), 1);

        for seq in 0..(SPSC_RING_CAPACITY as u64) {
            let Ok(rec) = cons.try_pop(&storage) else {
                assert_eq!(0, 1);
                return;
            };
            assert_eq!(rec.payload_a, seq);
            assert_eq!(rec.payload_b, seq ^ 0xFF);
        }
        assert_eq!(cons.try_pop(&storage), Err(SpscRingError::RingEmpty));
    }

    #[test]
    fn spsc_consumer_rejects_corrupted_indices() {
        let ctrl = SabControlPage::new_initialized();
        let storage = [SpscEventRecord::zeroed(); SPSC_RING_CAPACITY];
        let corrupt_head = (SPSC_RING_CAPACITY as u32) + 1;
        ctrl.spsc_producer
            .spsc_write_head
            .store(corrupt_head, Ordering::Release);
        let mut cons = SpscShadowConsumer::from_control_page(&ctrl);
        assert_eq!(
            cons.try_pop(&storage),
            Err(SpscRingError::CorruptedIndices {
                write_head: corrupt_head,
                read_tail: 0,
            })
        );
    }
}