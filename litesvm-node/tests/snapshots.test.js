// Saving and restoring the full litesvm state.

const assert = require('node:assert/strict')
const fs = require('node:fs')
const os = require('node:os')
const path = require('node:path')
const { test } = require('node:test')
const { RENT, catchError, newKeypair, newSvm, transferTo } = require('./helpers')

test('toBytes and restoreFromBytes roll accounts and the clock back', () => {
  const { svm, payer } = newSvm()
  const target = newKeypair().address
  svm.sendTransaction(transferTo(svm, payer, target, RENT).wire)
  svm.warpToSlot(500n)
  const snapshot = svm.toBytes()
  assert.ok(snapshot.length > 0)

  svm.sendTransaction(transferTo(svm, payer, target, RENT * 2n).wire)
  svm.warpToSlot(9_000n)
  assert.equal(svm.getBalance(target), RENT * 3n)

  svm.restoreFromBytes(snapshot)
  assert.equal(svm.getBalance(target), RENT)
  assert.equal(svm.getClock().slot, 500n)
})

test('saveToFile and restoreFromFile round-trip through a file', () => {
  const { svm, payer } = newSvm()
  const target = newKeypair().address
  svm.sendTransaction(transferTo(svm, payer, target, RENT + 7n).wire)
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'litesvm-node-'))
  const file = path.join(directory, 'state.bin')
  try {
    svm.saveToFile(file)
    assert.ok(fs.statSync(file).size > 0)
    svm.setAccountLamports(target, 1n)
    svm.restoreFromFile(file)
    assert.equal(svm.getBalance(target), RENT + 7n)
  } finally {
    fs.rmSync(directory, { recursive: true, force: true })
  }
})

test('a restored instance keeps its transaction history', () => {
  const { svm, payer } = newSvm()
  const { wire, signature } = transferTo(svm, payer, newKeypair().address, RENT + 5n)
  svm.sendTransaction(wire)
  svm.restoreFromBytes(svm.toBytes())
  assert.equal(svm.getTransaction(signature).signature, signature)
})

test('a snapshot can be loaded into a different instance', () => {
  const first = newSvm()
  const target = newKeypair().address
  first.svm.sendTransaction(transferTo(first.svm, first.payer, target, RENT + 11n).wire)
  const second = newSvm()
  second.svm.restoreFromBytes(first.svm.toBytes())
  assert.equal(second.svm.getBalance(target), RENT + 11n)
})

test('an unreadable snapshot is an error and leaves the state alone', () => {
  const { svm, payer } = newSvm()
  const target = newKeypair().address
  svm.sendTransaction(transferTo(svm, payer, target, RENT + 3n).wire)
  assert.match(
    catchError(() => svm.restoreFromBytes(Buffer.from('not a snapshot'))).message,
    /Failed to load snapshot/,
  )
  assert.match(
    catchError(() => svm.restoreFromFile(path.join(os.tmpdir(), 'litesvm-node-missing.bin')))
      .message,
    /Failed to load snapshot/,
  )
  assert.equal(svm.getBalance(target), RENT + 3n)
})
