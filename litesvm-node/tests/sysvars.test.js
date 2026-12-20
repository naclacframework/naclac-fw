// Reading and replacing sysvars, and warping the clock.

const assert = require('node:assert/strict')
const { test } = require('node:test')
const { SlotHistoryCheck } = require('..')
const { base58Encode, catchError, newSvm } = require('./helpers')

test('warpToSlot moves only the clock slot', () => {
  const { svm } = newSvm()
  const before = svm.getClock()
  svm.warpToSlot(123_456n)
  const after = svm.getClock()
  assert.equal(after.slot, 123_456n)
  assert.equal(after.epoch, before.epoch)
  assert.equal(after.unixTimestamp, before.unixTimestamp)
})

test('warpToSlot rejects a negative slot', () => {
  const { svm } = newSvm()
  assert.match(catchError(() => svm.warpToSlot(-1n)).message, /`slot` must not be negative/)
})

test('setClock round-trips, including negative timestamps', () => {
  const { svm } = newSvm()
  const clock = {
    slot: 10n,
    epochStartTimestamp: -5n,
    epoch: 2n,
    leaderScheduleEpoch: 3n,
    unixTimestamp: 1_700_000_000n,
  }
  svm.setClock(clock)
  assert.deepEqual(svm.getClock(), clock)
})

test('setClock rejects a field that does not fit', () => {
  const { svm } = newSvm()
  const clock = { ...svm.getClock(), unixTimestamp: 2n ** 63n }
  assert.match(catchError(() => svm.setClock(clock)).message, /`clock.unixTimestamp`/)
  const negativeSlot = { ...svm.getClock(), slot: -1n }
  assert.match(catchError(() => svm.setClock(negativeSlot)).message, /`clock.slot`/)
})

test('setRent changes what an account must hold to be rent exempt', () => {
  const { svm } = newSvm()
  svm.setRent({ lamportsPerByte: 1_000n })
  assert.equal(svm.getRent().lamportsPerByte, 1_000n)
  assert.equal(svm.getMinimumBalanceForRentExemption(0n), 128_000n)
  assert.equal(svm.getMinimumBalanceForRentExemption(72n), 200_000n)
})

test('setEpochSchedule round-trips', () => {
  const { svm } = newSvm()
  const schedule = {
    slotsPerEpoch: 100n,
    leaderScheduleSlotOffset: 50n,
    warmup: false,
    firstNormalEpoch: 0n,
    firstNormalSlot: 0n,
  }
  svm.setEpochSchedule(schedule)
  assert.deepEqual(svm.getEpochSchedule(), schedule)
})

test('setEpochRewards round-trips and rejects a bad blockhash', () => {
  const { svm } = newSvm()
  const rewards = {
    distributionStartingBlockHeight: 7n,
    numPartitions: 3n,
    parentBlockhash: base58Encode(Buffer.alloc(32, 9)),
    totalPoints: 2n ** 100n,
    totalRewards: 1_000n,
    distributedRewards: 400n,
    active: true,
  }
  svm.setEpochRewards(rewards)
  assert.deepEqual(svm.getEpochRewards(), rewards)
  const bad = { ...rewards, parentBlockhash: 'nope!' }
  assert.match(catchError(() => svm.setEpochRewards(bad)).message, /epochRewards.parentBlockhash/)
  const tooBig = { ...rewards, totalPoints: 2n ** 128n }
  assert.match(catchError(() => svm.setEpochRewards(tooBig)).message, /too large for a u128/)
})

test('setLastRestartSlot round-trips', () => {
  const { svm } = newSvm()
  svm.setLastRestartSlot(42n)
  assert.equal(svm.getLastRestartSlot(), 42n)
  assert.throws(() => svm.setLastRestartSlot(-1n), /must not be negative/)
})

test('setSlotHashes round-trips and rejects a malformed hash', () => {
  const { svm } = newSvm()
  const hashes = [
    { slot: 9n, hash: base58Encode(Buffer.alloc(32, 1)) },
    { slot: 8n, hash: base58Encode(Buffer.alloc(32, 2)) },
  ]
  svm.setSlotHashes(hashes)
  assert.deepEqual(svm.getSlotHashes(), hashes)
  assert.match(
    catchError(() => svm.setSlotHashes([{ slot: 1n, hash: '0OIl' }])).message,
    /slotHashes\[\].hash/,
  )
})

test('the slot history can be replaced, extended and queried', () => {
  const { svm } = newSvm()
  const bits = new BigUint64Array(16384)
  svm.setSlotHistory({ bits, nextSlot: 1n })
  assert.equal(svm.slotHistoryNewest(), 0n)
  svm.slotHistoryAdd(5n)
  assert.equal(svm.slotHistoryNewest(), 5n)
  assert.equal(svm.slotHistoryCheck(5n), SlotHistoryCheck.Found)
  assert.equal(svm.slotHistoryCheck(3n), SlotHistoryCheck.NotFound)
  assert.equal(svm.slotHistoryCheck(99n), SlotHistoryCheck.Future)
  assert.equal(svm.slotHistoryOldest(), 0n)
  const history = svm.getSlotHistory()
  assert.equal(history.nextSlot, 6n)
  assert.equal(history.bits.length, 16384)
})

test('a slot history with nextSlot 0 reports an error instead of wrapping', () => {
  const { svm } = newSvm()
  svm.setSlotHistory({ bits: new BigUint64Array(16384), nextSlot: 0n })
  assert.match(catchError(() => svm.slotHistoryNewest()).message, /nextSlot is 0/)
  assert.match(catchError(() => svm.slotHistoryCheck(1n)).message, /nextSlot is 0/)
})

test('setStakeHistory round-trips', () => {
  const { svm } = newSvm()
  const items = [
    { epoch: 3n, effective: 30n, activating: 3n, deactivating: 1n },
    { epoch: 2n, effective: 20n, activating: 2n, deactivating: 0n },
  ]
  svm.setStakeHistory(items)
  assert.deepEqual(svm.getStakeHistory(), items)
})

test('setClockUnixTimestamp rejects values that are not whole in-range numbers', () => {
  const { svm } = newSvm()
  svm.setClockUnixTimestamp(1_700_000_000)
  assert.equal(svm.getClock().unixTimestamp, 1_700_000_000n)
  for (const bad of [Number.NaN, Infinity, 1.5, 2 ** 70]) {
    assert.match(catchError(() => svm.setClockUnixTimestamp(bad)).message, /`unixTimestamp`/)
  }
  assert.equal(svm.getClock().unixTimestamp, 1_700_000_000n)
})

test('setSysvars restores the default clock', () => {
  const { svm } = newSvm()
  const original = svm.getClock()
  svm.warpToSlot(5n)
  svm.setSysvars()
  assert.deepEqual(svm.getClock(), original)
})
