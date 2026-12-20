// BigInt argument validation and the shape of a failed transaction's error.

const assert = require('node:assert/strict')
const { test } = require('node:test')
const { RENT, SYSTEM_PROGRAM, catchError, newKeypair, newSvm, transferTo } = require('./helpers')

const U64_MAX = 2n ** 64n - 1n

test('a negative BigInt argument is rejected, not turned into its absolute value', () => {
  const { svm } = newSvm()
  const target = newKeypair().address
  const error = catchError(() => svm.setAccountLamports(target, -5n))
  assert.match(error.message, /`lamports` must not be negative/)
  assert.equal(svm.getAccountInfo(target), null)
})

test('a BigInt wider than 64 bits is rejected, not truncated', () => {
  const { svm } = newSvm()
  const target = newKeypair().address
  assert.match(
    catchError(() => svm.airdrop(target, 2n ** 64n + 1n)).message,
    /`lamports` is too large/,
  )
  assert.equal(svm.getBalance(target), 0n)
})

test('the largest u64 is accepted by validation', () => {
  const { svm } = newSvm()
  const target = newKeypair().address
  svm.setAccountLamports(target, U64_MAX)
  assert.equal(svm.getBalance(target), U64_MAX)
})

test('getMinimumBalanceForRentExemption validates its size', () => {
  const { svm } = newSvm()
  assert.match(
    catchError(() => svm.getMinimumBalanceForRentExemption(-1n)).message,
    /`size` must not be negative/,
  )
  assert.ok(svm.getMinimumBalanceForRentExemption(0n) > 0n)
})

test('a malformed address names the offending text', () => {
  const { svm } = newSvm()
  assert.match(
    catchError(() => svm.getBalance('not-an-address')).message,
    /Invalid address 'not-an-address'/,
  )
})

test('setAccount stores data, owner and lamports exactly', () => {
  const { svm } = newSvm()
  const address = newKeypair().address
  const owner = newKeypair().address
  svm.setAccount(address, Buffer.from([1, 2, 3]), owner, 5_000_000n)
  const info = svm.getAccountInfo(address)
  assert.deepEqual([...info.data], [1, 2, 3])
  assert.equal(info.owner, owner)
  assert.equal(info.lamports, 5_000_000n)
  assert.match(
    catchError(() => svm.setAccount(address, Buffer.alloc(0), owner, -1n)).message,
    /must not be negative/,
  )
})

test('getProgramAccounts returns full account info for the owner', () => {
  const { svm } = newSvm()
  const owner = newKeypair().address
  const address = newKeypair().address
  svm.setAccount(address, Buffer.from([9]), owner, 1_000_000n)
  const accounts = svm.getProgramAccounts(owner)
  assert.equal(accounts.length, 1)
  assert.equal(accounts[0].pubkey, address)
  assert.equal(accounts[0].lamports, 1_000_000n)
  assert.equal(accounts[0].owner, owner)
  assert.deepEqual([...accounts[0].data], [9])
})

test('a successful transfer moves lamports', () => {
  const { svm, payer } = newSvm()
  const target = newKeypair().address
  const { wire, signature } = transferTo(svm, payer, target, 1_234_567n)
  const result = svm.sendTransaction(wire)
  assert.equal(result.signature, signature)
  assert.equal(svm.getBalance(target), 1_234_567n)
  assert.ok(result.logs.some((line) => line.startsWith(`Program ${SYSTEM_PROGRAM} invoke`)))
})

function failingTransfer(svm, payer) {
  const target = newKeypair().address
  return transferTo(svm, payer, target, U64_MAX)
}

test('a failed transaction throws an error carrying its logs and custom code', () => {
  const { svm, payer } = newSvm()
  const { wire } = failingTransfer(svm, payer)
  const error = catchError(() => svm.sendTransaction(wire))
  assert.match(error.message, /Transaction failed/)
  assert.ok(Array.isArray(error.logs))
  assert.ok(error.logs.some((line) => line.includes('failed')))
  assert.equal(error.customProgramErrorCode, 1)
})

test('simulating a failing transaction throws the same structured error', () => {
  const { svm, payer } = newSvm()
  const { wire } = failingTransfer(svm, payer)
  const error = catchError(() => svm.simulateTransaction(wire))
  assert.ok(error.logs.length > 0)
  assert.equal(error.customProgramErrorCode, 1)
})

test('getTransaction on a failed transaction throws the same structured error', () => {
  const { svm, payer } = newSvm()
  const { wire, signature } = failingTransfer(svm, payer)
  catchError(() => svm.sendTransaction(wire))
  const error = catchError(() => svm.getTransaction(signature))
  assert.equal(error.customProgramErrorCode, 1)
  assert.ok(error.logs.length > 0)
})

test('a failure with no custom code has logs but no customProgramErrorCode', () => {
  const { svm, payer } = newSvm()
  const { wire } = transferTo(svm, payer, newKeypair().address, RENT)
  svm.sendTransaction(wire)
  const error = catchError(() => svm.sendTransaction(wire))
  assert.match(error.message, /already been processed/)
  assert.ok(Array.isArray(error.logs))
  assert.equal(error.customProgramErrorCode, undefined)
})
