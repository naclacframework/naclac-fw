// Shared helpers for the litesvm-node tests: key generation, base58, and a
// hand-built signed System Program transfer, so the tests need no Solana SDK.

const crypto = require('node:crypto')
const { LiteSvm } = require('..')

const ALPHABET = '123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz'
const SYSTEM_PROGRAM = '11111111111111111111111111111111'
const TOKEN_PROGRAM = 'TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA'
const RENT = 1_000_000n

function base58Encode(bytes) {
  const hex = Buffer.from(bytes).toString('hex')
  let value = hex === '' ? 0n : BigInt('0x' + hex)
  let out = ''
  while (value > 0n) {
    out = ALPHABET[Number(value % 58n)] + out
    value /= 58n
  }
  for (const byte of bytes) {
    if (byte !== 0) break
    out = '1' + out
  }
  return out
}

function base58Decode(text) {
  let value = 0n
  for (const char of text) {
    const digit = ALPHABET.indexOf(char)
    if (digit < 0) throw new Error(`invalid base58 character ${char}`)
    value = value * 58n + BigInt(digit)
  }
  const hex = value === 0n ? '' : value.toString(16)
  const body = Buffer.from(hex.length % 2 ? '0' + hex : hex, 'hex')
  let zeros = 0
  while (zeros < text.length && text[zeros] === '1') zeros += 1
  return Buffer.concat([Buffer.alloc(zeros), body])
}

function newKeypair() {
  const { publicKey, privateKey } = crypto.generateKeyPairSync('ed25519')
  const pub = Buffer.from(publicKey.export({ format: 'der', type: 'spki' }).subarray(-32))
  const seed = Buffer.from(privateKey.export({ format: 'der', type: 'pkcs8' }).subarray(-32))
  return { privateKey, pub, secret64: Buffer.concat([seed, pub]), address: base58Encode(pub) }
}

function newSvm() {
  const payer = newKeypair()
  return { svm: new LiteSvm(payer.secret64), payer }
}

function shortVec(length) {
  const out = []
  let rest = length
  for (;;) {
    const byte = rest & 0x7f
    rest >>= 7
    if (rest === 0) {
      out.push(byte)
      return Buffer.from(out)
    }
    out.push(byte | 0x80)
  }
}

function transferData(lamports) {
  const data = Buffer.alloc(12)
  data.writeUInt32LE(2, 0)
  data.writeBigUInt64LE(lamports, 4)
  return data
}

function signedTransfer(payer, destination, lamports, blockhash) {
  const keys = [payer.pub, base58Decode(destination), base58Decode(SYSTEM_PROGRAM)]
  const data = transferData(lamports)
  const instruction = Buffer.concat([
    Buffer.from([2]),
    shortVec(2),
    Buffer.from([0, 1]),
    shortVec(data.length),
    data,
  ])
  const message = Buffer.concat([
    Buffer.from([1, 0, 1]),
    shortVec(keys.length),
    ...keys,
    base58Decode(blockhash),
    shortVec(1),
    instruction,
  ])
  const signature = crypto.sign(null, message, payer.privateKey)
  return {
    wire: Buffer.concat([shortVec(1), signature, message]),
    signature: base58Encode(signature),
  }
}

function transferTo(svm, payer, destination, lamports) {
  const { blockhash } = svm.getLatestBlockhash()
  return signedTransfer(payer, destination, lamports, blockhash)
}

function catchError(fn) {
  try {
    fn()
  } catch (error) {
    return error
  }
  throw new Error('expected the call to throw')
}

module.exports = {
  RENT,
  SYSTEM_PROGRAM,
  TOKEN_PROGRAM,
  base58Decode,
  base58Encode,
  catchError,
  newKeypair,
  newSvm,
  signedTransfer,
  transferTo,
}
