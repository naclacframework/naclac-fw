// The logs listener registry: delivery on success and failure, the slot and
// error arguments, isolation between listeners, and removal.

const assert = require('node:assert/strict')
const { test } = require('node:test')
const { RENT, SYSTEM_PROGRAM, catchError, newKeypair, newSvm, transferTo } = require('./helpers')

const U64_MAX = 2n ** 64n - 1n

function record(svm, programId = SYSTEM_PROGRAM) {
  const events = []
  const id = svm.addLogsListener(programId, (...args) => {
    events.push(args)
  })
  return { events, id }
}

test('a listener receives the logs, signature, clock slot and a null err on success', () => {
  const { svm, payer } = newSvm()
  svm.warpToSlot(777n)
  const { events } = record(svm)
  const { wire, signature } = transferTo(svm, payer, newKeypair().address, RENT)
  svm.sendTransaction(wire)
  assert.equal(events.length, 1)
  const [programId, logs, seenSignature, slot, err] = events[0]
  assert.equal(programId, SYSTEM_PROGRAM)
  assert.ok(logs.some((line) => line.startsWith(`Program ${SYSTEM_PROGRAM} invoke`)))
  assert.equal(seenSignature, signature)
  assert.equal(typeof slot, 'bigint')
  assert.equal(slot, 777n)
  assert.equal(err, null)
})

test('a listener also receives a failed transaction, with the failure text', () => {
  const { svm, payer } = newSvm()
  const { events } = record(svm)
  const { wire, signature } = transferTo(svm, payer, newKeypair().address, U64_MAX)
  catchError(() => svm.sendTransaction(wire))
  assert.equal(events.length, 1)
  const [, logs, seenSignature, , err] = events[0]
  assert.equal(seenSignature, signature)
  assert.ok(logs.some((line) => line.includes('failed')))
  assert.equal(typeof err, 'string')
  assert.match(err, /Transaction failed/)
})

test('a listener for another program is not called', () => {
  const { svm, payer } = newSvm()
  const { events } = record(svm, newKeypair().address)
  svm.sendTransaction(transferTo(svm, payer, newKeypair().address, RENT).wire)
  assert.equal(events.length, 0)
})

test('a removed listener is no longer called', () => {
  const { svm, payer } = newSvm()
  const { events, id } = record(svm)
  svm.removeLogsListener(id)
  svm.sendTransaction(transferTo(svm, payer, newKeypair().address, RENT).wire)
  assert.equal(events.length, 0)
})

test('a throwing listener does not stop the others, and its exception surfaces after commit', () => {
  const { svm, payer } = newSvm()
  const boom = new Error('listener boom')
  svm.addLogsListener(SYSTEM_PROGRAM, () => {
    throw boom
  })
  const { events } = record(svm)
  const target = newKeypair().address
  const { wire } = transferTo(svm, payer, target, RENT + 55n)
  const error = catchError(() => svm.sendTransaction(wire))
  assert.equal(error.message, 'listener boom')
  assert.equal(events.length, 1)
  assert.equal(svm.getBalance(target), RENT + 55n)
})

test('a throwing listener on a failed transaction rides along as listenerError', () => {
  const { svm, payer } = newSvm()
  const boom = new Error('listener boom')
  svm.addLogsListener(SYSTEM_PROGRAM, () => {
    throw boom
  })
  const { events } = record(svm)
  const { wire } = transferTo(svm, payer, newKeypair().address, U64_MAX)
  const error = catchError(() => svm.sendTransaction(wire))
  assert.match(error.message, /Transaction failed/)
  assert.equal(error.customProgramErrorCode, 1)
  assert.equal(error.listenerError.message, 'listener boom')
  assert.equal(events.length, 1)
})

test('a listener can remove itself while it runs', () => {
  const { svm, payer } = newSvm()
  const calls = []
  const id = svm.addLogsListener(SYSTEM_PROGRAM, () => {
    calls.push('called')
    svm.removeLogsListener(id)
  })
  svm.sendTransaction(transferTo(svm, payer, newKeypair().address, RENT).wire)
  svm.sendTransaction(transferTo(svm, payer, newKeypair().address, RENT + 1n).wire)
  assert.deepEqual(calls, ['called'])
})
