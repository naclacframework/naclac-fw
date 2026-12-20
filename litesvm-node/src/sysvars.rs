//! Plain-object views of the sysvars a test can read or replace, with the
//! checked conversions to and from the Solana types. Integer fields are
//! BigInts, so a value that does not fit its Rust type is an error rather than
//! a silently truncated number.

use {
    crate::convert::{bigint_to_i64, bigint_to_u128, bigint_to_u64, parse_hash},
    bv::BitVec,
    napi::bindgen_prelude::{BigInt, BigUint64Array, Result},
    napi_derive::napi,
    solana_clock::Clock as SolanaClock,
    solana_epoch_rewards::EpochRewards as SolanaEpochRewards,
    solana_epoch_schedule::EpochSchedule as SolanaEpochSchedule,
    solana_slot_hashes::SlotHashes,
    solana_slot_history::{Check, SlotHistory as SolanaSlotHistory},
    solana_stake_history::{StakeHistory as SolanaStakeHistory, StakeHistoryEntry},
};

/// The network time sysvar.
#[napi(object)]
pub struct Clock {
    pub slot: BigInt,
    pub epoch_start_timestamp: BigInt,
    pub epoch: BigInt,
    pub leader_schedule_epoch: BigInt,
    pub unix_timestamp: BigInt,
}

impl Clock {
    pub(crate) fn from_solana(clock: &SolanaClock) -> Self {
        Self {
            slot: BigInt::from(clock.slot),
            epoch_start_timestamp: BigInt::from(clock.epoch_start_timestamp),
            epoch: BigInt::from(clock.epoch),
            leader_schedule_epoch: BigInt::from(clock.leader_schedule_epoch),
            unix_timestamp: BigInt::from(clock.unix_timestamp),
        }
    }

    pub(crate) fn to_solana(&self) -> Result<SolanaClock> {
        Ok(SolanaClock {
            slot: bigint_to_u64(&self.slot, "clock.slot")?,
            epoch_start_timestamp: bigint_to_i64(
                &self.epoch_start_timestamp,
                "clock.epochStartTimestamp",
            )?,
            epoch: bigint_to_u64(&self.epoch, "clock.epoch")?,
            leader_schedule_epoch: bigint_to_u64(
                &self.leader_schedule_epoch,
                "clock.leaderScheduleEpoch",
            )?,
            unix_timestamp: bigint_to_i64(&self.unix_timestamp, "clock.unixTimestamp")?,
        })
    }
}

/// The rent sysvar. Only the rate is exposed: the exemption threshold and burn
/// percentage are deprecated fields of the Solana type with no effect.
#[napi(object)]
pub struct Rent {
    pub lamports_per_byte: BigInt,
}

/// The epoch schedule sysvar.
#[napi(object)]
pub struct EpochSchedule {
    pub slots_per_epoch: BigInt,
    pub leader_schedule_slot_offset: BigInt,
    pub warmup: bool,
    pub first_normal_epoch: BigInt,
    pub first_normal_slot: BigInt,
}

impl EpochSchedule {
    pub(crate) fn from_solana(schedule: &SolanaEpochSchedule) -> Self {
        Self {
            slots_per_epoch: BigInt::from(schedule.slots_per_epoch),
            leader_schedule_slot_offset: BigInt::from(schedule.leader_schedule_slot_offset),
            warmup: schedule.warmup,
            first_normal_epoch: BigInt::from(schedule.first_normal_epoch),
            first_normal_slot: BigInt::from(schedule.first_normal_slot),
        }
    }

    pub(crate) fn to_solana(&self) -> Result<SolanaEpochSchedule> {
        Ok(SolanaEpochSchedule {
            slots_per_epoch: bigint_to_u64(&self.slots_per_epoch, "epochSchedule.slotsPerEpoch")?,
            leader_schedule_slot_offset: bigint_to_u64(
                &self.leader_schedule_slot_offset,
                "epochSchedule.leaderScheduleSlotOffset",
            )?,
            warmup: self.warmup,
            first_normal_epoch: bigint_to_u64(
                &self.first_normal_epoch,
                "epochSchedule.firstNormalEpoch",
            )?,
            first_normal_slot: bigint_to_u64(
                &self.first_normal_slot,
                "epochSchedule.firstNormalSlot",
            )?,
        })
    }
}

/// The epoch rewards sysvar. `parentBlockhash` is base58.
#[napi(object)]
pub struct EpochRewards {
    pub distribution_starting_block_height: BigInt,
    pub num_partitions: BigInt,
    pub parent_blockhash: String,
    pub total_points: BigInt,
    pub total_rewards: BigInt,
    pub distributed_rewards: BigInt,
    pub active: bool,
}

impl EpochRewards {
    pub(crate) fn from_solana(rewards: &SolanaEpochRewards) -> Self {
        Self {
            distribution_starting_block_height: BigInt::from(
                rewards.distribution_starting_block_height,
            ),
            num_partitions: BigInt::from(rewards.num_partitions),
            parent_blockhash: rewards.parent_blockhash.to_string(),
            total_points: BigInt::from(rewards.total_points),
            total_rewards: BigInt::from(rewards.total_rewards),
            distributed_rewards: BigInt::from(rewards.distributed_rewards),
            active: rewards.active,
        }
    }

    pub(crate) fn to_solana(&self) -> Result<SolanaEpochRewards> {
        Ok(SolanaEpochRewards {
            distribution_starting_block_height: bigint_to_u64(
                &self.distribution_starting_block_height,
                "epochRewards.distributionStartingBlockHeight",
            )?,
            num_partitions: bigint_to_u64(&self.num_partitions, "epochRewards.numPartitions")?,
            parent_blockhash: parse_hash(&self.parent_blockhash, "epochRewards.parentBlockhash")?,
            total_points: bigint_to_u128(&self.total_points, "epochRewards.totalPoints")?,
            total_rewards: bigint_to_u64(&self.total_rewards, "epochRewards.totalRewards")?,
            distributed_rewards: bigint_to_u64(
                &self.distributed_rewards,
                "epochRewards.distributedRewards",
            )?,
            active: self.active,
        })
    }
}

/// One entry of the slot hashes sysvar. `hash` is base58.
#[napi(object)]
pub struct SlotHashEntry {
    pub slot: BigInt,
    pub hash: String,
}

pub(crate) fn slot_hashes_to_entries(hashes: &SlotHashes) -> Vec<SlotHashEntry> {
    hashes
        .slot_hashes()
        .iter()
        .map(|(slot, hash)| SlotHashEntry {
            slot: BigInt::from(*slot),
            hash: hash.to_string(),
        })
        .collect()
}

pub(crate) fn slot_hashes_from_entries(entries: &[SlotHashEntry]) -> Result<SlotHashes> {
    let mut parsed = Vec::with_capacity(entries.len());
    for entry in entries {
        let slot = bigint_to_u64(&entry.slot, "slotHashes[].slot")?;
        let hash = parse_hash(&entry.hash, "slotHashes[].hash")?;
        parsed.push((slot, hash));
    }
    Ok(SlotHashes::from_iter(parsed))
}

/// The slot history sysvar: `bits` is the bit vector's 64-bit words.
#[napi(object)]
pub struct SlotHistory {
    pub bits: BigUint64Array,
    pub next_slot: BigInt,
}

impl SlotHistory {
    pub(crate) fn from_solana(history: &SolanaSlotHistory) -> Self {
        let words = history.bits.clone().into_boxed_slice().to_vec();
        Self {
            bits: BigUint64Array::from(words),
            next_slot: BigInt::from(history.next_slot),
        }
    }

    pub(crate) fn to_solana(&self) -> Result<SolanaSlotHistory> {
        Ok(SolanaSlotHistory {
            bits: BitVec::from(self.bits.to_vec()),
            next_slot: bigint_to_u64(&self.next_slot, "slotHistory.nextSlot")?,
        })
    }
}

/// Where a slot sits relative to the slot history.
#[napi(string_enum)]
pub enum SlotHistoryCheck {
    Future,
    TooOld,
    Found,
    NotFound,
}

impl From<Check> for SlotHistoryCheck {
    fn from(check: Check) -> Self {
        match check {
            Check::Future => Self::Future,
            Check::TooOld => Self::TooOld,
            Check::Found => Self::Found,
            Check::NotFound => Self::NotFound,
        }
    }
}

/// One epoch of the stake history sysvar.
#[napi(object)]
pub struct StakeHistoryItem {
    pub epoch: BigInt,
    pub effective: BigInt,
    pub activating: BigInt,
    pub deactivating: BigInt,
}

pub(crate) fn stake_history_to_items(history: &SolanaStakeHistory) -> Vec<StakeHistoryItem> {
    history
        .iter()
        .map(|(epoch, entry)| StakeHistoryItem {
            epoch: BigInt::from(*epoch),
            effective: BigInt::from(entry.effective),
            activating: BigInt::from(entry.activating),
            deactivating: BigInt::from(entry.deactivating),
        })
        .collect()
}

pub(crate) fn stake_history_from_items(items: &[StakeHistoryItem]) -> Result<SolanaStakeHistory> {
    let mut history = SolanaStakeHistory::default();
    for item in items {
        let epoch = bigint_to_u64(&item.epoch, "stakeHistory[].epoch")?;
        history.add(
            epoch,
            StakeHistoryEntry {
                effective: bigint_to_u64(&item.effective, "stakeHistory[].effective")?,
                activating: bigint_to_u64(&item.activating, "stakeHistory[].activating")?,
                deactivating: bigint_to_u64(&item.deactivating, "stakeHistory[].deactivating")?,
            },
        );
    }
    Ok(history)
}
