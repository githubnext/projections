// A reconnecting viewer page's proof check (`viewer/proof.ts`): it sends its token only to a server that proves, with
// the token's HMAC of a fresh nonce, that it holds it.
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {proofOf, serverProves} from '../dist/ui/viewer/proof.js'

const base = new URL('http://127.0.0.1:4100/ab12/')

test("a proof is the token's HMAC of the nonce, as the viewer makes it", async () => {
  // The same token and nonce as the CLI's `a_proof_is_the_tokens_hmac_of_the_nonce`.
  assert.equal(
    await proofOf('ab12', '0123456789abcdef0123456789abcdef'),
    'cd93c26d7535683215295eaeb9b2b69fed1e4244412cc11b8b4ddc94c4dc7b10',
  )
})

test('only a server that proves it holds the token passes, and the token is never sent to ask', async () => {
  const asked = []
  const server = answer => async (url, init) => {
    asked.push({url: String(url), init})
    const nonce = new URL(url).searchParams.get('nonce')
    return new Response(await answer(nonce), {status: 200})
  }
  assert.equal(
    await serverProves(
      base,
      undefined,
      server(nonce => proofOf('ab12', nonce)),
    ),
    true,
  )
  // Another process at the port: no proof, a proof for another token, or one replayed for another nonce.
  assert.equal(
    await serverProves(
      base,
      undefined,
      server(() => 'not a proof'),
    ),
    false,
  )
  assert.equal(
    await serverProves(
      base,
      undefined,
      server(nonce => proofOf('ab13', nonce)),
    ),
    false,
  )
  assert.equal(
    await serverProves(
      base,
      undefined,
      server(() => proofOf('ab12', '0'.repeat(32))),
    ),
    false,
  )
  assert.equal(await serverProves(base, undefined, async () => new Response('', {status: 404})), false)
  assert.equal(
    await serverProves(base, undefined, async () => {
      throw new TypeError('refused')
    }),
    false,
  )
  for (const {url, init} of asked) {
    assert.ok(!url.includes('ab12'), url)
    assert.equal(new URL(url).pathname, '/proof')
    assert.equal(init.referrerPolicy, 'no-referrer')
  }
  // Each ask has its own nonce.
  assert.equal(new Set(asked.map(({url}) => new URL(url).searchParams.get('nonce'))).size, asked.length)
})
