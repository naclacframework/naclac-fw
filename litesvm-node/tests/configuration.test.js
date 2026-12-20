// Execution settings: compute budget, signature and blockhash checks, history
// and log limits, feature sets, programs and native mints.

const assert = require('node:assert/strict')
const { test } = require('node:test')
const { FeatureSet } = require('..')
const {
  RENT,
  TOKEN_PROGRAM,
  base58Encode,
  catchError,
  newKeypair,
  newSvm,
  signedTransfer,
  transferTo,
} = require('./helpers')

const BUDGET_FIELDS = [
  'computeUnitLimit',
  'log64Units',
  'createProgramAddressUnits',
  'invokeUnits',
  'maxInstructionStackDepth',
  'maxInstructionTraceLength',
  'sha256BaseCost',
  'sha256ByteCost',
  'sha256MaxSlices',
  'maxCallDepth',
  'stackFrameSize',
  'logPubkeyUnits',
  'cpiBytesPerUnit',
  'sysvarBaseCost',
  'secp256K1RecoverCost',
  'syscallBaseCost',
  'curve25519EdwardsValidatePointCost',
  'curve25519EdwardsAddCost',
  'curve25519EdwardsSubtractCost',
  'curve25519EdwardsMultiplyCost',
  'curve25519EdwardsMsmBaseCost',
  'curve25519EdwardsMsmIncrementalCost',
  'curve25519RistrettoValidatePointCost',
  'curve25519RistrettoAddCost',
  'curve25519RistrettoSubtractCost',
  'curve25519RistrettoMultiplyCost',
  'curve25519RistrettoMsmBaseCost',
  'curve25519RistrettoMsmIncrementalCost',
  'heapSize',
  'heapCost',
  'memOpBaseCost',
  'altBn128G1AdditionCost',
  'altBn128G2AdditionCost',
  'altBn128G1MultiplicationCost',
  'altBn128G2MultiplicationCost',
  'altBn128PairingOnePairCostFirst',
  'altBn128PairingOnePairCostOther',
  'bigModularExponentiationBaseCost',
  'bigModularExponentiationCostDivisor',
  'poseidonCostCoefficientA',
  'poseidonCostCoefficientC',
  'getRemainingComputeUnitsCost',
  'altBn128G1Compress',
  'altBn128G1Decompress',
  'altBn128G2Compress',
  'altBn128G2Decompress',
  'bls12381G1AddCost',
  'bls12381G2AddCost',
  'bls12381G1SubtractCost',
  'bls12381G2SubtractCost',
  'bls12381G1MultiplyCost',
  'bls12381G2MultiplyCost',
  'bls12381G1DecompressCost',
  'bls12381G2DecompressCost',
  'bls12381G1ValidateCost',
  'bls12381G2ValidateCost',
  'bls12381OnePairCost',
  'bls12381AdditionalPairCost',
]

function budgetWith(value) {
  return Object.fromEntries(BUDGET_FIELDS.map((field, index) => [field, value + BigInt(index)]))
}

test('the compute budget is null until one is set, then round-trips every field', () => {
  const { svm } = newSvm()
  assert.equal(svm.getComputeBudget(), null)
  const budget = budgetWith(1_000n)
  svm.setComputeBudget(budget)
  assert.deepEqual(svm.getComputeBudget(), budget)
})

test('a compute budget field that does not fit is rejected by name', () => {
  const { svm } = newSvm()
  const negative = { ...budgetWith(1n), invokeUnits: -1n }
  assert.match(catchError(() => svm.setComputeBudget(negative)).message, /computeBudget.invokeUnits/)
  const wide = { ...budgetWith(1n), heapSize: 2n ** 32n }
  assert.match(catchError(() => svm.setComputeBudget(wide)).message, /computeBudget.heapSize/)
  assert.equal(svm.getComputeBudget(), null)
})

test('sigverify can be read and switched', () => {
  const { svm } = newSvm()
  assert.equal(svm.getSigverify(), true)
  svm.setSigverify(false)
  assert.equal(svm.getSigverify(), false)
})

test('the blockhash check decides whether an unknown blockhash is accepted', () => {
  const { svm, payer } = newSvm()
  const unknown = base58Encode(Buffer.alloc(32, 7))
  const target = newKeypair().address
  const rejected = catchError(() =>
    svm.sendTransaction(signedTransfer(payer, target, RENT, unknown).wire),
  )
  assert.match(rejected.message, /[Bb]lockhash/)
  svm.setBlockhashCheck(false)
  svm.sendTransaction(signedTransfer(payer, target, RENT + 1n, unknown).wire)
  assert.equal(svm.getBalance(target), RENT + 1n)
})

test('disabling the transaction history lets an identical transaction run again', () => {
  const { svm, payer } = newSvm()
  const { wire } = transferTo(svm, payer, newKeypair().address, RENT)
  svm.sendTransaction(wire)
  assert.match(catchError(() => svm.sendTransaction(wire)).message, /already been processed/)
  svm.setTransactionHistory(0n)
  svm.sendTransaction(wire)
})

test('a log bytes limit truncates the logs and null removes the limit', () => {
  const { svm, payer } = newSvm()
  svm.setLogBytesLimit(10n)
  const limited = svm.sendTransaction(transferTo(svm, payer, newKeypair().address, RENT).wire)
  assert.ok(limited.logs.some((line) => line.toLowerCase().includes('truncated')))
  svm.setLogBytesLimit(null)
  const unlimited = svm.sendTransaction(transferTo(svm, payer, newKeypair().address, RENT + 1n).wire)
  assert.ok(!unlimited.logs.some((line) => line.toLowerCase().includes('truncated')))
  assert.match(catchError(() => svm.setLogBytesLimit(-1n)).message, /`limit` must not be negative/)
})

test('setLamports and the reload methods run without error', () => {
  const { svm } = newSvm()
  svm.setLamports(5_000_000_000n)
  svm.setBuiltins()
  svm.setDefaultPrograms()
  svm.setPrecompiles()
  assert.match(catchError(() => svm.setLamports(-1n)).message, /must not be negative/)
})

test('a FeatureSet starts empty, activates and deactivates features', () => {
  const feature = newKeypair().address
  const set = new FeatureSet()
  assert.equal(set.isActive(feature), false)
  assert.equal(set.activatedSlot(feature), null)
  set.activate(feature, 12n)
  assert.equal(set.isActive(feature), true)
  assert.equal(set.activatedSlot(feature), 12n)
  assert.deepEqual(set.getActiveFeatures(), [feature])
  assert.equal(set.getActiveFeaturesCount(), 1)
  set.deactivate(feature)
  assert.equal(set.isActive(feature), false)
  assert.deepEqual(set.getActiveFeatures(), [])
  assert.equal(set.getInactiveFeatures().includes(feature), true)
  assert.equal(set.getInactiveFeaturesCount(), set.getInactiveFeatures().length)
})

test('a FeatureSet rejects a bad id and a bad slot instead of using a default', () => {
  const set = new FeatureSet()
  assert.match(catchError(() => set.isActive('nope')).message, /Invalid address 'nope'/)
  assert.match(
    catchError(() => set.activate(newKeypair().address, -1n)).message,
    /`slot` must not be negative/,
  )
  assert.equal(set.getActiveFeaturesCount(), 0)
})

test('FeatureSet.allEnabled activates every feature and can be installed', () => {
  const all = FeatureSet.allEnabled()
  assert.ok(all.getActiveFeaturesCount() > 0)
  assert.equal(all.getInactiveFeaturesCount(), 0)
  const { svm, payer } = newSvm()
  svm.setFeatureSet(all)
  svm.sendTransaction(transferTo(svm, payer, newKeypair().address, RENT).wire)
})

test('programs that are not valid are rejected, by bytes and by loader', () => {
  const { svm } = newSvm()
  const program = newKeypair().address
  assert.throws(() => svm.addProgramFromBytes(program, Buffer.from('not an elf')))
  assert.throws(() =>
    svm.addProgramWithLoader(program, Buffer.from('not an elf'), TOKEN_PROGRAM),
  )
  assert.match(
    catchError(() => svm.addProgramWithLoader(program, Buffer.alloc(0), 'nope')).message,
    /Invalid address 'nope'/,
  )
})

test('withNativeMints creates the wrapped SOL mint for the loaded token program', () => {
  const { svm } = newSvm()
  svm.withNativeMints()
  const mint = svm.getAccountInfo('So11111111111111111111111111111111111111112')
  assert.notEqual(mint, null)
  assert.equal(mint.owner, TOKEN_PROGRAM)
  assert.equal(mint.data.length, 82)
  assert.equal(mint.data[44], 9)
  assert.equal(mint.data[45], 1)
})
