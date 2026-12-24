// The way into a running copy, for whoever can read its folder: each side signs a word the other one made up, so the secret itself is never sent.
import crypto from 'node:crypto';
export const sign = (secret, what, word) => crypto.createHmac('sha256', secret).update(`${what}:${word}`).digest('hex');
export async function knock(at, secret) {
  const word = crypto.randomUUID(), v = await (await fetch(at + '/launch', { headers: { 'x-word': word } })).json(); if (v.sign !== sign(secret, 'here', word)) throw Error('that isn’t Willcall');
  return (await (await fetch(at + '/launch', { method: 'POST', headers: { 'x-sign': sign(secret, 'open', v.word) } })).json()).go;
}
